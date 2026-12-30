//! Content providers: Modrinth and CurseForge.

mod curseforge;
mod jar;
mod markup;
mod model;
mod modrinth;
mod resolve;
mod sources;

use std::{collections::HashMap, future::Future};

use basalt_core::error::AppError;
use tokio_util::sync::CancellationToken;

pub use curseforge::{CurseForge, CurseForgeTransport, Direct, fingerprint};
pub use jar::{ModInfo, read_mod, read_plugin};
pub use model::{
    Author, Category, Channel, Dependency, DependencyKind, Environment, File, Hit, License, Link,
    LinkKind, LocalFile, Picture, Project, ProjectKind, SearchPage, SearchQuery, Sort, Source,
    Version, VersionFilter,
};
pub use modrinth::Modrinth;
pub use resolve::{Installed, Optional, Plan, Planned, Problem, Request, Target, pick, resolve};
pub use sources::Sources;

/// A place to find content. Every answer keeps the identifiers of its source.
pub trait ContentProvider: Sync {
    fn search(
        &self,
        query: &SearchQuery,
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<SearchPage, AppError>> + Send;

    /// A project by identifier or short name.
    fn project(
        &self,
        id: &str,
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<Project, AppError>> + Send;

    /// Several projects, in any order. Unknown ones are left out.
    fn projects(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<Vec<Project>, AppError>> + Send;

    /// Versions of a project, newest first and without their changes.
    fn versions(
        &self,
        project: &str,
        filter: &VersionFilter,
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<Vec<Version>, AppError>> + Send;

    /// Several versions, in any order. Unknown ones are left out.
    fn versions_by_id(
        &self,
        ids: &[String],
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<Vec<Version>, AppError>> + Send;

    /// Finds which version each file belongs to. The answer goes by SHA-1.
    fn identify(
        &self,
        files: &[LocalFile],
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<HashMap<String, Version>, AppError>> + Send;

    /// Newest version that passes the filter for each file, by the SHA-1 of the file.
    fn newest(
        &self,
        files: &[LocalFile],
        filter: &VersionFilter,
        channels: &[Channel],
        cancel: &CancellationToken,
    ) -> impl Future<Output = Result<HashMap<String, Version>, AppError>> + Send;
}
