//! Every source as if it were one. Identifiers say where they come from, so projects of both can
//! be mixed: `AANobbMI` is of Modrinth and `curseforge:394468` of CurseForge.

use std::{collections::HashMap, sync::Arc};

use basalt_core::error::AppError;
use futures::{
    StreamExt, TryStreamExt,
    future::{join, try_join},
    stream,
};
use tokio_util::sync::CancellationToken;

use crate::{
    Channel, ContentProvider, CurseForge, LocalFile, Modrinth, Project, SearchPage, SearchQuery,
    Source, Version, VersionFilter,
};

impl Source {
    /// Source of a project or version, by its identifier.
    #[must_use]
    pub fn of(id: &str) -> Self {
        if id.starts_with(crate::curseforge::PREFIX) {
            Self::CurseForge
        } else {
            Self::Modrinth
        }
    }
}

pub struct Sources<'a> {
    pub modrinth: &'a Modrinth,
    /// Only with a key.
    pub curseforge: Option<Arc<CurseForge>>,
}

fn split<T: Clone>(all: &[T], id: impl Fn(&T) -> Option<&str>) -> (Vec<T>, Vec<T>) {
    all.iter().cloned().partition(|one| {
        let source = id(one).map_or(Source::Modrinth, Source::of);
        source == Source::Modrinth
    })
}

impl Sources<'_> {
    fn curseforge(&self) -> Result<&CurseForge, AppError> {
        let site = self.curseforge.as_deref();
        site.ok_or_else(|| AppError::NoKey("CurseForge".into()))
    }

    /// Asks one of the sources.
    ///
    /// # Errors
    /// Network errors, cancellation, or [`AppError::NoKey`].
    pub async fn search_in(
        &self,
        source: Source,
        query: &SearchQuery,
        cancel: &CancellationToken,
    ) -> Result<SearchPage, AppError> {
        match source {
            Source::Modrinth => self.modrinth.search(query, cancel).await,
            Source::CurseForge => self.curseforge()?.search(query, cancel).await,
        }
    }

    /// Asks several sources at once and mixes their results, taking one of each in turns. The same
    /// project can appear twice: nothing says that two with one name are the same.
    ///
    /// # Errors
    /// As [`Self::search_in`], when no source answered.
    pub async fn search_all(
        &self,
        query: &SearchQuery,
        cancel: &CancellationToken,
    ) -> Result<SearchPage, AppError> {
        let half = SearchQuery {
            offset: query.offset / 2,
            limit: query.limit / 2,
            ..query.clone()
        };
        let (first, second) = join(
            self.search_in(Source::Modrinth, &half, cancel),
            self.search_in(Source::CurseForge, &half, cancel),
        )
        .await;
        if cancel.is_cancelled() {
            return Err(AppError::Cancelled);
        }
        let (first, second, failed) = match (first, second) {
            (Ok(first), Ok(second)) => (first, second, None),
            (Err(error), Err(_)) => return Err(error),
            (Ok(page), Err(error)) => {
                tracing::warn!(%error, "CurseForge did not answer");
                (page, SearchPage::default(), Some(Source::CurseForge))
            }
            (Err(error), Ok(page)) => {
                tracing::warn!(%error, "Modrinth did not answer");
                (page, SearchPage::default(), Some(Source::Modrinth))
            }
        };
        let (mut hits, mut others) = (Vec::new(), second.hits.into_iter());
        for hit in first.hits {
            hits.push(hit);
            hits.extend(others.next());
        }
        hits.extend(others);
        Ok(SearchPage {
            hits,
            // Each page has half of each one, so the longest list decides how many there are.
            total: first.total.max(second.total).saturating_mul(2),
            failed,
        })
    }

    /// One version with its changes.
    ///
    /// # Errors
    /// As [`Self::search_in`].
    pub async fn version(&self, id: &str, cancel: &CancellationToken) -> Result<Version, AppError> {
        match Source::of(id) {
            Source::Modrinth => self.modrinth.version(id, cancel).await,
            Source::CurseForge => self.curseforge()?.version(id, cancel).await,
        }
    }

    /// Several versions of one project with their changes, in any order.
    ///
    /// # Errors
    /// As [`Self::search_in`].
    pub async fn versions_with_changes(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let (versions, others) = split(ids, |id| Some(id));
        let mut found = Vec::new();
        if !versions.is_empty() {
            found = self.modrinth.versions_by_id(&versions, cancel).await?;
        }
        if !others.is_empty() {
            // It only gives the changes of one file at a time.
            let site = self.curseforge()?;
            let one = |id: String| async move { site.version(&id, cancel).await };
            let rest: Vec<_> = stream::iter(others)
                .map(one)
                .buffered(4)
                .try_collect()
                .await?;
            found.extend(rest);
        }
        Ok(found)
    }
}

/// In lists, what belongs to a source that cannot be used is left out, like anything unknown.
impl ContentProvider for Sources<'_> {
    async fn search(
        &self,
        query: &SearchQuery,
        cancel: &CancellationToken,
    ) -> Result<SearchPage, AppError> {
        self.search_in(Source::Modrinth, query, cancel).await
    }

    async fn project(&self, id: &str, cancel: &CancellationToken) -> Result<Project, AppError> {
        match Source::of(id) {
            Source::Modrinth => self.modrinth.project(id, cancel).await,
            Source::CurseForge => self.curseforge()?.project(id, cancel).await,
        }
    }

    async fn projects(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Project>, AppError> {
        let (first, second) = split(ids, |id| Some(id));
        let other = async {
            match &self.curseforge {
                Some(site) => site.projects(&second, cancel).await,
                None => Ok(Vec::new()),
            }
        };
        let (mut all, more) = try_join(self.modrinth.projects(&first, cancel), other).await?;
        all.extend(more);
        Ok(all)
    }

    async fn versions(
        &self,
        project: &str,
        filter: &VersionFilter,
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        match Source::of(project) {
            Source::Modrinth => self.modrinth.versions(project, filter, cancel).await,
            Source::CurseForge => self.curseforge()?.versions(project, filter, cancel).await,
        }
    }

    async fn versions_by_id(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> Result<Vec<Version>, AppError> {
        let (first, second) = split(ids, |id| Some(id));
        let other = async {
            match &self.curseforge {
                Some(site) => site.versions_by_id(&second, cancel).await,
                None => Ok(Vec::new()),
            }
        };
        let (mut all, more) = try_join(self.modrinth.versions_by_id(&first, cancel), other).await?;
        all.extend(more);
        Ok(all)
    }

    /// `CurseForge` is only asked about what Modrinth does not know.
    async fn identify(
        &self,
        files: &[LocalFile],
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Version>, AppError> {
        let mut all = self.modrinth.identify(files, cancel).await?;
        if let Some(site) = &self.curseforge {
            let rest: Vec<LocalFile> = files
                .iter()
                .filter(|file| file.fingerprint.is_some() && !all.contains_key(&file.sha1))
                .cloned()
                .collect();
            if !rest.is_empty() {
                all.extend(site.identify(&rest, cancel).await?);
            }
        }
        Ok(all)
    }

    async fn newest(
        &self,
        files: &[LocalFile],
        filter: &VersionFilter,
        channels: &[Channel],
        cancel: &CancellationToken,
    ) -> Result<HashMap<String, Version>, AppError> {
        let (first, second) = split(files, |file| file.project.as_deref());
        let own = async {
            if first.is_empty() {
                return Ok(HashMap::new());
            }
            self.modrinth.newest(&first, filter, channels, cancel).await
        };
        let other = async {
            match &self.curseforge {
                Some(site) => site.newest(&second, filter, channels, cancel).await,
                None => Ok(HashMap::new()),
            }
        };
        let (mut all, more) = try_join(own, other).await?;
        all.extend(more);
        Ok(all)
    }
}
