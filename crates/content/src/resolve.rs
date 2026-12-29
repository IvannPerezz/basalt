//! Decides what else must be installed.

use std::collections::{HashMap, HashSet, VecDeque};

use basalt_core::error::AppError;
use tokio_util::sync::CancellationToken;

use crate::{
    Channel, ContentProvider, DependencyKind, Project, ProjectKind, Version, VersionFilter,
};

/// The instance that will receive the content.
#[derive(Debug, Clone)]
pub struct Target {
    /// Empty if it does not matter, as in a proxy.
    pub game: String,
    pub loader: Option<String>,
    /// Least finished versions that are chosen without asking.
    pub channel: Channel,
}

impl Target {
    #[must_use]
    pub fn filter(&self, kind: ProjectKind) -> VersionFilter {
        VersionFilter {
            games: Some(self.game.clone())
                .filter(|game| !game.is_empty())
                .into_iter()
                .collect(),
            loaders: kind.loaders(self.loader.as_deref(), &self.game),
        }
    }

    /// Whether a version works here.
    #[must_use]
    pub fn accepts(&self, kind: ProjectKind, version: &Version) -> bool {
        let filter = self.filter(kind);
        // Without a loader there are no mods, and an empty list would allow all of them.
        !filter.loaders.is_empty() && filter.allows(version)
    }
}

/// Something the user wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub project: String,
    pub kind: ProjectKind,
    /// A version chosen by the user. It is respected even if it is not for this game.
    pub version: Option<String>,
}

/// What the instance already has from the same source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub project: String,
    pub version: String,
    /// The user does not want it to change.
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub kind: ProjectKind,
    pub version: Version,
    /// Project that needs it. `None` if the user asked for it.
    pub needed_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Optional {
    pub project: String,
    pub kind: ProjectKind,
    pub wanted_by: String,
}

/// All of them name projects by identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Problem {
    /// Nothing works with this game and loader.
    NoVersion {
        project: String,
        needed_by: Option<String>,
    },
    /// Its author says that they do not work together.
    Conflict { project: String, with: String },
    /// Another version is needed, and the user does not want it to change.
    Locked { project: String, needed_by: String },
    /// The source does not have it.
    External { file: String, needed_by: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// What was asked for goes first.
    pub items: Vec<Planned>,
    pub optional: Vec<Optional>,
    pub problems: Vec<Problem>,
}

/// The newest version that is finished enough, or the newest one if none is.
#[must_use]
pub fn pick(versions: Vec<Version>, channel: Channel) -> Option<Version> {
    let index = versions
        .iter()
        .position(|version| version.channel <= channel)
        .unwrap_or(0);
    versions.into_iter().nth(index)
}

struct Wanted {
    project: String,
    kind: ProjectKind,
    version: Option<String>,
    needed_by: Option<String>,
}

struct Resolver<'a, P> {
    provider: &'a P,
    target: &'a Target,
    cancel: &'a CancellationToken,
    /// Versions already received, by identifier.
    known: HashMap<String, Version>,
    installed: HashMap<&'a str, &'a Installed>,
    /// Projects whose version was chosen by the user.
    chosen: HashSet<String>,
    queue: VecDeque<Wanted>,
    plan: Plan,
}

/// Finds everything that is needed to install some projects, without changing anything.
///
/// A version that names an exact version of another project gets it, unless something newer is
/// already there: authors rarely update that value, and going back breaks other mods more often.
///
/// # Errors
/// Network errors or cancellation. What cannot be installed is part of the answer.
pub async fn resolve<P: ContentProvider>(
    provider: &P,
    target: &Target,
    requests: Vec<Request>,
    installed: &[Installed],
    cancel: &CancellationToken,
) -> Result<Plan, AppError> {
    let mut ids: Vec<String> = installed.iter().map(|one| one.version.clone()).collect();
    ids.extend(requests.iter().filter_map(|one| one.version.clone()));
    let known = provider.versions_by_id(&ids, cancel).await?;
    let mut resolver = Resolver {
        provider,
        target,
        cancel,
        known: known.into_iter().map(|v| (v.id.clone(), v)).collect(),
        installed: installed
            .iter()
            .map(|one| (one.project.as_str(), one))
            .collect(),
        chosen: requests
            .iter()
            .filter(|one| one.version.is_some())
            .map(|one| one.project.clone())
            .collect(),
        queue: requests
            .into_iter()
            .map(|one| Wanted {
                project: one.project,
                kind: one.kind,
                version: one.version,
                needed_by: None,
            })
            .collect(),
        plan: Plan::default(),
    };
    while let Some(wanted) = resolver.queue.pop_front() {
        resolver.visit(wanted).await?;
    }
    resolver.finish();
    Ok(resolver.plan)
}

impl<P: ContentProvider> Resolver<'_, P> {
    async fn visit(&mut self, wanted: Wanted) -> Result<(), AppError> {
        let exact = match &wanted.version {
            Some(id) => self.version(id).await?,
            None => None,
        };
        let Some(needed_by) = wanted.needed_by else {
            return self.asked(wanted, exact).await;
        };
        let exact = exact.filter(|version| self.target.accepts(wanted.kind, version));
        let planned = self
            .plan
            .items
            .iter()
            .position(|one| one.version.project == wanted.project);
        if let Some(index) = planned {
            let now = &self.plan.items[index];
            if let Some(exact) = exact
                && exact.id != now.version.id
                && !self.chosen.contains(&wanted.project)
            {
                // The first exact version wins over the newest one, and then the newest exact one.
                let first = now.needed_by.is_none() || !self.exact(&now.version.id);
                if first || exact.published > now.version.published {
                    self.known.insert(exact.id.clone(), exact.clone());
                    self.plan.items[index].version = exact.clone();
                    self.add_dependencies(wanted.kind, &exact).await?;
                }
            }
            return Ok(());
        }
        if let Some(&current) = self.installed.get(wanted.project.as_str()) {
            let older = exact.as_ref().is_some_and(|exact| {
                exact.id != current.version
                    && self
                        .known
                        .get(&current.version)
                        .is_none_or(|now| now.published < exact.published)
            });
            if !older {
                return Ok(());
            }
            if current.locked {
                self.plan.problems.push(Problem::Locked {
                    project: wanted.project,
                    needed_by,
                });
                return Ok(());
            }
        }
        let version = match exact {
            Some(version) => Some(version),
            None => self.newest(&wanted.project, wanted.kind).await?,
        };
        self.add(wanted.project, wanted.kind, version, Some(needed_by))
            .await
    }

    async fn asked(&mut self, wanted: Wanted, exact: Option<Version>) -> Result<(), AppError> {
        if self
            .plan
            .items
            .iter()
            .any(|one| one.version.project == wanted.project)
        {
            return Ok(());
        }
        let version = match (exact, &wanted.version) {
            (None, None) => self.newest(&wanted.project, wanted.kind).await?,
            (exact, _) => exact.filter(|version| version.project == wanted.project),
        };
        self.add(wanted.project, wanted.kind, version, None).await
    }

    async fn add(
        &mut self,
        project: String,
        kind: ProjectKind,
        version: Option<Version>,
        needed_by: Option<String>,
    ) -> Result<(), AppError> {
        let Some(version) = version else {
            self.plan
                .problems
                .push(Problem::NoVersion { project, needed_by });
            return Ok(());
        };
        self.plan.items.push(Planned {
            kind,
            version: version.clone(),
            needed_by,
        });
        self.add_dependencies(kind, &version).await
    }

    async fn add_dependencies(
        &mut self,
        kind: ProjectKind,
        version: &Version,
    ) -> Result<(), AppError> {
        for dependency in &version.dependencies {
            if !matches!(
                dependency.kind,
                DependencyKind::Required | DependencyKind::Optional
            ) {
                continue;
            }
            let project = match (&dependency.project, &dependency.version) {
                (Some(project), _) => Some(project.clone()),
                (None, Some(id)) => self.version(id).await?.map(|version| version.project),
                (None, None) => None,
            };
            let required = dependency.kind == DependencyKind::Required;
            let Some(project) = project else {
                if required {
                    self.plan.problems.push(Problem::External {
                        file: dependency.file.clone().unwrap_or_default(),
                        needed_by: version.project.clone(),
                    });
                }
                continue;
            };
            // A resource pack can need a mod, but not the other way round.
            let kind = match kind {
                ProjectKind::Mod | ProjectKind::Plugin => kind,
                other => self.kind(&project, other).await?,
            };
            if required {
                self.queue.push_back(Wanted {
                    project,
                    kind,
                    version: dependency.version.clone(),
                    needed_by: Some(version.project.clone()),
                });
            } else if kind != ProjectKind::Plugin || self.kind(&project, kind).await? == kind {
                // Plugins also name the mods that they go well with, and a server cannot use them.
                self.plan.optional.push(Optional {
                    project,
                    kind,
                    wanted_by: version.project.clone(),
                });
            }
        }
        Ok(())
    }

    /// Whether a planned or installed version asks for exactly this one.
    fn exact(&self, id: &str) -> bool {
        self.plan
            .items
            .iter()
            .flat_map(|one| &one.version.dependencies)
            .any(|d| d.kind == DependencyKind::Required && d.version.as_deref() == Some(id))
    }

    async fn version(&mut self, id: &str) -> Result<Option<Version>, AppError> {
        if !self.known.contains_key(id) {
            let found = self
                .provider
                .versions_by_id(&[id.into()], self.cancel)
                .await?;
            self.known
                .extend(found.into_iter().map(|v| (v.id.clone(), v)));
        }
        Ok(self.known.get(id).cloned())
    }

    async fn newest(&self, project: &str, kind: ProjectKind) -> Result<Option<Version>, AppError> {
        let filter = self.target.filter(kind);
        if filter.loaders.is_empty() {
            return Ok(None);
        }
        let versions = self.provider.versions(project, &filter, self.cancel).await;
        match versions {
            Ok(versions) => Ok(pick(versions, self.target.channel)),
            // It was removed from the source.
            Err(AppError::NotFound(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn kind(&self, project: &str, parent: ProjectKind) -> Result<ProjectKind, AppError> {
        let found = self
            .provider
            .projects(&[project.into()], self.cancel)
            .await?;
        let kinds = found
            .into_iter()
            .next()
            .map(|p: Project| p.kinds)
            .unwrap_or_default();
        Ok(if kinds.contains(&parent) {
            parent
        } else {
            kinds.first().copied().unwrap_or(parent)
        })
    }

    /// Leaves only what matters once everything is chosen.
    fn finish(&mut self) {
        let mut present: HashMap<&str, &str> = self
            .installed
            .values()
            .map(|one| (one.project.as_str(), one.version.as_str()))
            .collect();
        for one in &self.plan.items {
            present.insert(&one.version.project, &one.version.id);
        }
        let new: HashSet<&str> = self
            .plan
            .items
            .iter()
            .map(|one| one.version.project.as_str())
            .collect();
        let mut conflicts = Vec::new();
        for version in present.values().filter_map(|&id| {
            let planned = self
                .plan
                .items
                .iter()
                .map(|one| &one.version)
                .find(|v| v.id == id);
            planned.or_else(|| self.known.get(id))
        }) {
            for dependency in &version.dependencies {
                let Some(project) = dependency.project.as_deref() else {
                    continue;
                };
                let there = present.get(project);
                if dependency.kind == DependencyKind::Incompatible
                    && there.is_some_and(|id| dependency.version.as_ref().is_none_or(|v| v == id))
                    // Conflicts that were there before are not news.
                    && (new.contains(project) || new.contains(version.project.as_str()))
                {
                    conflicts.push(Problem::Conflict {
                        project: version.project.clone(),
                        with: project.into(),
                    });
                }
            }
        }
        let mut seen = HashSet::new();
        self.plan.optional.retain(|one| {
            !present.contains_key(one.project.as_str()) && seen.insert(one.project.clone())
        });
        // A version that was replaced may have left dependencies that nobody needs now.
        let mut needed: HashSet<String> = HashSet::new();
        loop {
            let before = needed.len();
            for one in &self.plan.items {
                let project = &one.version.project;
                if one.needed_by.is_none() || needed.contains(project) {
                    needed.insert(project.clone());
                    needed.extend(one.version.dependencies.iter().filter_map(|d| {
                        let project = d
                            .project
                            .clone()
                            .or_else(|| Some(self.known.get(d.version.as_ref()?)?.project.clone()));
                        project.filter(|_| d.kind == DependencyKind::Required)
                    }));
                }
            }
            if needed.len() == before {
                break;
            }
        }
        self.plan
            .items
            .retain(|one| needed.contains(&one.version.project));
        self.plan.problems.extend(conflicts);
        let mut seen = HashSet::new();
        self.plan
            .problems
            .retain(|problem| seen.insert(problem.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dependency, SearchPage, SearchQuery};

    #[derive(Default)]
    struct Shelf(Vec<Version>);

    impl ContentProvider for Shelf {
        async fn search(
            &self,
            _: &SearchQuery,
            _: &CancellationToken,
        ) -> Result<SearchPage, AppError> {
            unreachable!()
        }
        async fn project(&self, _: &str, _: &CancellationToken) -> Result<Project, AppError> {
            unreachable!()
        }
        async fn projects(
            &self,
            _: &[String],
            _: &CancellationToken,
        ) -> Result<Vec<Project>, AppError> {
            Ok(Vec::new())
        }
        async fn versions(
            &self,
            project: &str,
            filter: &VersionFilter,
            _: &CancellationToken,
        ) -> Result<Vec<Version>, AppError> {
            let mut found: Vec<_> = self
                .0
                .iter()
                .filter(|v| v.project == project && filter.allows(v))
                .cloned()
                .collect();
            found.sort_by(|a, b| b.published.cmp(&a.published));
            Ok(found)
        }
        async fn versions_by_id(
            &self,
            ids: &[String],
            _: &CancellationToken,
        ) -> Result<Vec<Version>, AppError> {
            Ok(self
                .0
                .iter()
                .filter(|v| ids.contains(&v.id))
                .cloned()
                .collect())
        }
        async fn identify(
            &self,
            _: &[crate::LocalFile],
            _: &CancellationToken,
        ) -> Result<HashMap<String, Version>, AppError> {
            unreachable!()
        }
        async fn newest(
            &self,
            _: &[crate::LocalFile],
            _: &VersionFilter,
            _: &[Channel],
            _: &CancellationToken,
        ) -> Result<HashMap<String, Version>, AppError> {
            unreachable!()
        }
    }

    /// `sodium-2` is the second version of `sodium`. Dependencies are written as `!sodium` for an
    /// incompatible one, `?sodium` for an optional one and `sodium-1` for an exact version.
    fn version(id: &str, dependencies: &[&str]) -> Version {
        let (project, number) = id.split_once('-').unwrap();
        Version {
            id: id.into(),
            project: project.into(),
            name: id.into(),
            number: number.into(),
            channel: Channel::Release,
            games: vec!["1".into()],
            loaders: vec!["fabric".into()],
            published: format!("2026-01-0{number}"),
            downloads: 0,
            changelog: None,
            files: Vec::new(),
            dependencies: dependencies
                .iter()
                .map(|text| {
                    let (kind, name) = match text.split_at(1) {
                        ("!", name) => (DependencyKind::Incompatible, name),
                        ("?", name) => (DependencyKind::Optional, name),
                        _ => (DependencyKind::Required, *text),
                    };
                    let project = name.split('-').next().unwrap();
                    Dependency {
                        kind,
                        project: Some(project.into()),
                        version: name.contains('-').then(|| name.into()),
                        file: None,
                    }
                })
                .collect(),
        }
    }

    async fn plan(shelf: Vec<Version>, asked: &[&str], installed: &[(&str, bool)]) -> Plan {
        let target = Target {
            game: "1".into(),
            loader: Some("fabric".into()),
            channel: Channel::Release,
        };
        let requests = asked
            .iter()
            .map(|text| Request {
                project: text.split('-').next().unwrap().into(),
                kind: ProjectKind::Mod,
                version: text.contains('-').then(|| (*text).into()),
            })
            .collect();
        let installed: Vec<_> = installed
            .iter()
            .map(|(id, locked)| Installed {
                project: id.split('-').next().unwrap().into(),
                version: (*id).into(),
                locked: *locked,
            })
            .collect();
        resolve(
            &Shelf(shelf),
            &target,
            requests,
            &installed,
            &CancellationToken::new(),
        )
        .await
        .unwrap()
    }

    fn ids(plan: &Plan) -> Vec<&str> {
        plan.items
            .iter()
            .map(|one| one.version.id.as_str())
            .collect()
    }

    #[tokio::test]
    async fn follows_dependencies_and_cycles() {
        let shelf = vec![
            version("a-1", &["b", "?extra"]),
            version("b-1", &["c"]),
            version("c-1", &["a"]),
            version("c-2", &["a", "b"]),
        ];
        let plan = plan(shelf, &["a"], &[]).await;
        assert_eq!(ids(&plan), ["a-1", "b-1", "c-2"]);
        assert_eq!(plan.items[2].needed_by.as_deref(), Some("b"));
        assert_eq!(plan.optional[0].project, "extra");
        assert!(plan.problems.is_empty());
    }

    #[tokio::test]
    async fn an_exact_version_wins_over_the_newest() {
        let shelf = || {
            vec![
                version("iris-1", &["sodium-2"]),
                version("sodium-1", &[]),
                version("sodium-2", &[]),
                version("sodium-3", &["lib"]),
                version("lib-1", &[]),
            ]
        };
        for asked in [&["iris"][..], &["iris", "sodium"], &["sodium", "iris"]] {
            let plan = plan(shelf(), asked, &[]).await;
            let mut found = ids(&plan);
            found.sort_unstable();
            assert_eq!(found, ["iris-1", "sodium-2"], "{asked:?}");
        }
        // The user knows better.
        assert_eq!(
            ids(&plan(shelf(), &["sodium-1", "iris"], &[]).await),
            ["sodium-1", "iris-1"]
        );
    }

    #[tokio::test]
    async fn respects_what_is_installed() {
        let shelf = || {
            vec![
                version("iris-1", &["sodium-2"]),
                version("sodium-1", &[]),
                version("sodium-2", &[]),
                version("sodium-3", &[]),
            ]
        };
        assert_eq!(
            ids(&plan(shelf(), &["iris"], &[("sodium-2", false)]).await),
            ["iris-1"]
        );
        assert_eq!(
            ids(&plan(shelf(), &["iris"], &[("sodium-3", false)]).await),
            ["iris-1"]
        );
        assert_eq!(
            ids(&plan(shelf(), &["iris"], &[("sodium-1", false)]).await),
            ["iris-1", "sodium-2"]
        );
        let locked = plan(shelf(), &["iris"], &[("sodium-1", true)]).await;
        assert_eq!(ids(&locked), ["iris-1"]);
        assert!(
            matches!(&locked.problems[..], [Problem::Locked { project, .. }] if project == "sodium")
        );
    }

    #[tokio::test]
    async fn explains_what_does_not_work() {
        let mut other = version("other-1", &[]);
        other.games = vec!["2".into()];
        let shelf = vec![
            version("a-1", &["other", "!b"]),
            version("b-1", &[]),
            version("c-1", &["!a-9"]),
            other,
        ];
        let plan = plan(shelf, &["a", "missing"], &[("b-1", false), ("c-1", false)]).await;
        assert_eq!(ids(&plan), ["a-1"]);
        assert_eq!(
            plan.problems,
            [
                Problem::NoVersion {
                    project: "missing".into(),
                    needed_by: None
                },
                Problem::NoVersion {
                    project: "other".into(),
                    needed_by: Some("a".into())
                },
                Problem::Conflict {
                    project: "a".into(),
                    with: "b".into()
                },
            ]
        );
    }

    #[test]
    fn unfinished_versions_are_the_last_choice() {
        let make = |id: &str, channel| Version {
            channel,
            ..version(id, &[])
        };
        let list = vec![
            make("a-3", Channel::Alpha),
            make("a-2", Channel::Beta),
            make("a-1", Channel::Release),
        ];
        assert_eq!(pick(list.clone(), Channel::Release).unwrap().id, "a-1");
        assert_eq!(pick(list.clone(), Channel::Beta).unwrap().id, "a-2");
        assert_eq!(
            pick(list[..2].to_vec(), Channel::Release).unwrap().id,
            "a-3"
        );
        assert_eq!(pick(Vec::new(), Channel::Release), None);
    }
}
