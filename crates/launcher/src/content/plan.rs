//! What a change would do, to show it before doing it.

use std::collections::{HashMap, HashSet};

use basalt_content::{
    Channel, ContentProvider, Installed, LocalFile, Problem, Project, ProjectKind, Request, Target,
    Version, resolve,
};
use basalt_core::error::AppError;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{Entry, LinkTo, files, loader_name, same_place};
use crate::{Launcher, LoaderVersionId};

/// The mod that makes shaders work.
const IRIS: &str = "YL57xq9U";
/// Mods that load shaders.
const SHADER_MODS: &[&str] = &["iris", "oculus", "optifine", "canvas"];

/// Something to install.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ContentRequest {
    /// Identifier, not the short name.
    pub project: String,
    pub kind: ProjectKind,
    /// The best one for the instance if nothing is chosen.
    pub version: Option<String>,
}

/// An exact version of a plan that was accepted.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Chosen {
    pub kind: ProjectKind,
    pub version: String,
    /// Others need it, so it is enabled even if it was not.
    pub needed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProjectRef {
    pub id: String,
    pub title: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct VersionChanges {
    pub id: String,
    /// HTML that is safe to show. `None` if the author wrote nothing.
    pub changelog: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PlanItem {
    pub project: ProjectRef,
    pub kind: ProjectKind,
    pub version: String,
    pub number: String,
    pub channel: Channel,
    pub size: u64,
    /// The user has to download it from its page.
    pub manual: bool,
    /// Name of the project that needs it.
    pub needed_by: Option<String>,
    /// Version that it replaces.
    pub replaces: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OptionalItem {
    pub project: ProjectRef,
    pub kind: ProjectKind,
    pub wanted_by: String,
}

/// With the names of the projects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlanProblem {
    NoVersion {
        project: String,
        needed_by: Option<String>,
    },
    /// The instance has no mod loader.
    NoLoader {
        project: String,
    },
    Conflict {
        project: String,
        with: String,
    },
    Locked {
        project: String,
        needed_by: String,
    },
    External {
        file: String,
        needed_by: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct InstallPlan {
    pub items: Vec<PlanItem>,
    pub optional: Vec<OptionalItem>,
    pub problems: Vec<PlanProblem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Update {
    pub path: String,
    pub world: Option<String>,
    pub kind: ProjectKind,
    pub project: ProjectRef,
    /// Installed version.
    pub from: String,
    pub version: String,
    pub number: String,
    pub channel: Channel,
    /// What changes, as safe HTML.
    pub changelog: Option<String>,
    /// Another installed project that asks for a different version.
    pub held_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameChange {
    /// New versions of what does not work as it is.
    pub plan: InstallPlan,
    /// Names of what works without changes.
    pub kept: Vec<String>,
    /// Mods without a version for the new game. They would be disabled.
    pub incompatible: Vec<Stopped>,
    /// Names of what cannot be checked.
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Stopped {
    pub path: String,
    pub title: String,
}

fn reference(id: &str, names: &HashMap<String, Project>) -> ProjectRef {
    let project = names.get(id);
    ProjectRef {
        id: id.into(),
        title: project.map_or_else(|| id.into(), |p| p.title.clone()),
        icon_url: project.and_then(|p| p.icon_url.clone()),
    }
}

fn linked(entry: &Entry) -> Option<(&Entry, &LinkTo, &String)> {
    Some((entry, entry.link.as_ref()?, entry.sha1.as_ref()?))
}

impl Launcher {
    /// Everything that installing some projects means for an instance.
    ///
    /// # Errors
    /// Network errors, unknown instance, I/O or database errors.
    pub async fn plan_content(
        &self,
        id: &str,
        requests: Vec<ContentRequest>,
        world: Option<&str>,
    ) -> Result<InstallPlan, AppError> {
        let instance = self.store.get(id)?;
        for request in &requests {
            // Refuses what an instance cannot use before asking anyone.
            files::folder(request.kind, world)?;
        }
        let entries = self.entries(&instance).await?;
        let target = Target {
            game: instance.game.clone(),
            loader: loader_name(&instance).map(Into::into),
            channel: self.store.settings()?.channel,
        };
        let shader = requests
            .iter()
            .find(|one| one.kind == ProjectKind::Shader)
            .map(|one| one.project.clone());
        let mut plan = self
            .resolve_plan(&target, requests, &entries, world)
            .await?;
        let has_shaders = entries.iter().any(|(entry, enabled)| {
            let id = entry.mod_id.as_deref().unwrap_or_default();
            *enabled && SHADER_MODS.contains(&id.to_lowercase().as_str())
        });
        let planned = plan.items.iter().any(|one| one.project.id == IRIS);
        if let Some(shader) = shader
            && !has_shaders
            && !planned
        {
            let ids = [IRIS.to_owned(), shader.clone()];
            let found = self
                .sources()
                .projects(&ids, &CancellationToken::new())
                .await?;
            let names = found.into_iter().map(|p| (p.id.clone(), p)).collect();
            let project = reference(&shader, &names).title;
            if target.loader.is_none() {
                plan.problems.push(PlanProblem::NoLoader { project });
            } else {
                plan.optional.retain(|one| one.project.id != IRIS);
                plan.optional.push(OptionalItem {
                    project: reference(IRIS, &names),
                    kind: ProjectKind::Mod,
                    wanted_by: project,
                });
            }
        }
        Ok(plan)
    }

    pub(super) async fn resolve_plan(
        &self,
        target: &Target,
        requests: Vec<ContentRequest>,
        entries: &[(Entry, bool)],
        world: Option<&str>,
    ) -> Result<InstallPlan, AppError> {
        let never = CancellationToken::new();
        // A disabled file does not help the ones that need it.
        let installed: Vec<Installed> = entries
            .iter()
            .filter(|(entry, enabled)| *enabled && same_place(entry, entry.kind, world))
            .filter_map(|(entry, _)| {
                let link = entry.link.as_ref()?;
                Some(Installed {
                    project: link.project.clone(),
                    version: link.version.clone(),
                    locked: entry.locked,
                })
            })
            .collect();
        let requests = requests
            .into_iter()
            .map(|one| Request {
                project: one.project,
                kind: one.kind,
                version: one.version,
            })
            .collect();
        let plan = resolve(&self.sources(), target, requests, &installed, &never).await?;

        let mut ids: HashSet<String> = HashSet::new();
        for one in &plan.items {
            ids.insert(one.version.project.clone());
            ids.extend(one.needed_by.clone());
        }
        for one in &plan.optional {
            ids.extend([one.project.clone(), one.wanted_by.clone()]);
        }
        for problem in &plan.problems {
            match problem.clone() {
                Problem::NoVersion { project, needed_by } => {
                    ids.insert(project);
                    ids.extend(needed_by);
                }
                Problem::Conflict { project, with } => ids.extend([project, with]),
                Problem::Locked { project, needed_by } => ids.extend([project, needed_by]),
                Problem::External { needed_by, .. } => ids.extend([needed_by]),
            }
        }
        let ids: Vec<String> = ids.into_iter().collect();
        let found = self.sources().projects(&ids, &never).await?;
        let names: HashMap<String, Project> =
            found.into_iter().map(|p| (p.id.clone(), p)).collect();
        let title = |id: &str| reference(id, &names).title;

        Ok(InstallPlan {
            items: plan
                .items
                .iter()
                .map(|one| PlanItem {
                    project: reference(&one.version.project, &names),
                    kind: one.kind,
                    version: one.version.id.clone(),
                    number: one.version.number.clone(),
                    channel: one.version.channel,
                    size: one.version.file().map_or(0, |file| file.size),
                    manual: one.version.file().is_some_and(|file| file.url.is_none()),
                    needed_by: one.needed_by.as_deref().map(title),
                    replaces: entries.iter().find_map(|(entry, _)| {
                        let link = entry.link.as_ref()?;
                        let same = link.project == one.version.project
                            && same_place(entry, one.kind, world);
                        same.then(|| entry.number().unwrap_or_default())
                    }),
                })
                .collect(),
            optional: plan
                .optional
                .iter()
                .map(|one| OptionalItem {
                    project: reference(&one.project, &names),
                    kind: one.kind,
                    wanted_by: title(&one.wanted_by),
                })
                .collect(),
            problems: plan
                .problems
                .into_iter()
                .map(|problem| match problem {
                    Problem::NoVersion {
                        project,
                        needed_by: None,
                    } if target.loader.is_none()
                        && names
                            .get(&project)
                            .is_some_and(|p| p.kinds.contains(&ProjectKind::Mod)) =>
                    {
                        PlanProblem::NoLoader {
                            project: title(&project),
                        }
                    }
                    Problem::NoVersion { project, needed_by } => PlanProblem::NoVersion {
                        project: title(&project),
                        needed_by: needed_by.as_deref().map(title),
                    },
                    Problem::Conflict { project, with } => PlanProblem::Conflict {
                        project: title(&project),
                        with: title(&with),
                    },
                    Problem::Locked { project, needed_by } => PlanProblem::Locked {
                        project: title(&project),
                        needed_by: title(&needed_by),
                    },
                    Problem::External { file, needed_by } => PlanProblem::External {
                        file,
                        needed_by: title(&needed_by),
                    },
                })
                .collect(),
        })
    }

    /// Newest version for `target` of each file, by its SHA-1. A file is never offered something
    /// less finished than what it already is, unless the settings allow it.
    async fn newest_for(
        &self,
        target: &Target,
        entries: &[&Entry],
    ) -> Result<HashMap<String, Version>, AppError> {
        let never = CancellationToken::new();
        let mut groups: HashMap<(ProjectKind, Channel), Vec<LocalFile>> = HashMap::new();
        for (entry, link, hash) in entries.iter().filter_map(|entry| linked(entry)) {
            let channel = link.channel.max(target.channel);
            groups
                .entry((entry.kind, channel))
                .or_default()
                .push(LocalFile {
                    sha1: hash.clone(),
                    fingerprint: None,
                    project: Some(link.project.clone()),
                });
        }
        let mut all = HashMap::new();
        for ((kind, channel), files) in groups {
            let filter = target.filter(kind);
            // An empty filter would accept any loader.
            if !filter.loaders.is_empty() {
                let channels = channel.and_better();
                let sources = self.sources();
                all.extend(sources.newest(&files, &filter, &channels, &never).await?);
            }
        }
        Ok(all)
    }

    /// Newer versions of the content of an instance. Locked files are left out.
    ///
    /// # Errors
    /// Network errors, unknown instance, I/O or database errors.
    pub async fn check_updates(&self, id: &str) -> Result<Vec<Update>, AppError> {
        let instance = self.store.get(id)?;
        let mut entries = self.entries(&instance).await?;
        self.complete_links(&mut entries).await?;
        let target = Target {
            game: instance.game.clone(),
            loader: loader_name(&instance).map(Into::into),
            channel: self.store.settings()?.channel,
        };
        // The author of a modpack chose versions that work together.
        let pack = self.store.pack(id)?;
        let free: Vec<&Entry> = entries
            .iter()
            .map(|(entry, _)| entry)
            .filter(|entry| !entry.locked && !pack.as_ref().is_some_and(|pack| pack.owns(entry)))
            .collect();
        self.updates_of(&target, &entries, &free).await
    }

    /// Newer versions of the files that are `free` to change.
    pub(super) async fn updates_of(
        &self,
        target: &Target,
        entries: &[(Entry, bool)],
        free: &[&Entry],
    ) -> Result<Vec<Update>, AppError> {
        let newest = self.newest_for(target, free).await?;
        let newer = |entry: &Entry| {
            let (_, link, hash) = linked(entry).filter(|(_, link, _)| !link.is_blank())?;
            newest
                .get(hash)
                .filter(|new| new.id != link.version && new.published > link.published)
        };
        // Some projects only work with an exact version of another one.
        let staying: Vec<String> = entries
            .iter()
            .filter(|(_, enabled)| *enabled)
            .filter_map(|(entry, _)| Some(entry.link.as_ref()?.version.clone()))
            .collect();
        let staying = if free.iter().any(|entry| newer(entry).is_some()) {
            let never = CancellationToken::new();
            self.sources().versions_by_id(&staying, &never).await?
        } else {
            Vec::new()
        };
        let mut held: HashMap<&str, (&str, &str)> = HashMap::new();
        for (entry, _) in entries.iter().filter(|(_, enabled)| *enabled) {
            let Some(link) = &entry.link else { continue };
            let after = Some(entry)
                .filter(|entry| !entry.locked)
                .and_then(newer)
                .or_else(|| staying.iter().find(|version| version.id == link.version));
            for dependency in after.into_iter().flat_map(|version| &version.dependencies) {
                if dependency.kind == basalt_content::DependencyKind::Required
                    && let (Some(project), Some(version)) =
                        (&dependency.project, &dependency.version)
                {
                    held.insert(project, (version, &link.title));
                }
            }
        }
        let mut updates: Vec<Update> = free
            .iter()
            .filter_map(|entry| {
                let (new, link) = (newer(entry)?, entry.link.as_ref()?);
                Some(Update {
                    path: entry.path.clone(),
                    world: files::world_of(&entry.path).map(Into::into),
                    kind: entry.kind,
                    project: ProjectRef {
                        id: link.project.clone(),
                        title: link.title.clone(),
                        icon_url: link.icon_url.clone(),
                    },
                    from: link.number.clone(),
                    version: new.id.clone(),
                    number: new.number.clone(),
                    channel: new.channel,
                    changelog: new.changelog.clone(),
                    held_by: held
                        .get(link.project.as_str())
                        .filter(|(version, _)| *version != new.id)
                        .map(|(_, title)| (*title).into()),
                })
            })
            .collect();
        updates.sort_by_key(|one| one.project.title.to_lowercase());
        Ok(updates)
    }

    /// What would happen to the content with another game or loader. Nothing changes yet.
    ///
    /// # Errors
    /// Network errors, unknown instance, I/O or database errors.
    pub async fn plan_game(
        &self,
        id: &str,
        game: &str,
        loader: Option<&LoaderVersionId>,
    ) -> Result<GameChange, AppError> {
        self.check_versions(game, loader)?;
        let instance = self.store.get(id)?;
        let mut entries = self.entries(&instance).await?;
        self.complete_links(&mut entries).await?;
        let target = Target {
            game: game.into(),
            loader: loader.map(|l| l.kind.id().into()),
            channel: self.store.settings()?.channel,
        };
        let never = CancellationToken::new();
        let enabled = entries.iter().filter(|(_, enabled)| *enabled);
        let enabled: Vec<&Entry> = enabled.map(|(entry, _)| entry).collect();
        let ids: Vec<String> = enabled
            .iter()
            .filter_map(|entry| Some(entry.link.as_ref()?.version.clone()))
            .collect();
        let current: HashMap<String, Version> = self
            .sources()
            .versions_by_id(&ids, &never)
            .await?
            .into_iter()
            .map(|version| (version.id.clone(), version))
            .collect();
        let works = |entry: &Entry| {
            let link = entry.link.as_ref()?;
            let version = current.get(&link.version)?;
            Some(target.accepts(entry.kind, version))
        };
        // Data packs belong to a world, which the game itself has to update.
        let (stuck, rest): (Vec<&Entry>, Vec<&Entry>) = enabled
            .into_iter()
            .partition(|e| works(e) == Some(false) && e.kind != ProjectKind::DataPack);
        let movable: Vec<&Entry> = stuck.iter().copied().filter(|e| !e.locked).collect();
        let mut newest = self.newest_for(&target, &movable).await?;
        // An unfinished version is better than none.
        let missing: Vec<&Entry> = movable
            .into_iter()
            .filter(|e| {
                e.sha1
                    .as_ref()
                    .is_some_and(|hash| !newest.contains_key(hash))
            })
            .collect();
        let any = Target {
            channel: Channel::Alpha,
            ..target.clone()
        };
        newest.extend(self.newest_for(&any, &missing).await?);

        let mut change = GameChange {
            plan: InstallPlan {
                items: Vec::new(),
                optional: Vec::new(),
                problems: Vec::new(),
            },
            kept: Vec::new(),
            incompatible: Vec::new(),
            unknown: Vec::new(),
        };
        let mut requests = Vec::new();
        for entry in stuck {
            let new = entry.sha1.as_ref().and_then(|hash| newest.get(hash));
            match (new, entry.kind) {
                (Some(new), _) => requests.push(ContentRequest {
                    project: new.project.clone(),
                    kind: entry.kind,
                    version: Some(new.id.clone()),
                }),
                (None, ProjectKind::Mod) => change.incompatible.push(Stopped {
                    path: entry.path.clone(),
                    title: entry.title(),
                }),
                // The game still opens with an old pack.
                (None, _) => change.unknown.push(entry.title()),
            }
        }
        for entry in &rest {
            if works(entry) == Some(true) {
                change.kept.push(entry.title());
            } else {
                change.unknown.push(entry.title());
            }
        }
        if !requests.is_empty() {
            let mut plan = self
                .resolve_plan(&target, requests, &staying(&rest), None)
                .await?;
            for item in &mut plan.items {
                item.replaces = entries.iter().find_map(|(entry, _)| {
                    let link = entry.link.as_ref()?;
                    (link.project == item.project.id && entry.kind == item.kind)
                        .then(|| entry.number().unwrap_or_default())
                });
            }
            // Nothing new is offered while changing the game.
            plan.optional.clear();
            change.plan = plan;
        }
        for names in [&mut change.kept, &mut change.unknown] {
            names.sort_by_key(|name| name.to_lowercase());
        }
        Ok(change)
    }
}

fn staying(entries: &[&Entry]) -> Vec<(Entry, bool)> {
    entries.iter().map(|&entry| (entry.clone(), true)).collect()
}
