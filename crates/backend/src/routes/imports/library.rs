use std::collections::BTreeMap;
use std::path::PathBuf;

use axum::Json;
use axum::extract::State;
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::routes::auth::AuthCtx;
use crate::safe_path;
use crate::services::imports::{Destination, FileKind, NewImportFile};
use crate::services::libraries::{Exclusions, ExternalLibrary, PathStatus};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct LayoutBody {
    destination: Destination,
    groups: Vec<Group>,
}

#[derive(Debug, Deserialize)]
struct Group {
    folder: String,
    date: Option<NaiveDate>,
    count: u32,
    extensions: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Layout {
    folders: Vec<LayoutFolder>,
    excluded_by: Option<String>,
}

#[derive(Debug, Serialize)]
struct LayoutFolder {
    path: String,
    count: u32,
    new: bool,
}

pub async fn layout(
    State(state): State<AppState>,
    ctx: AuthCtx,
    Json(body): Json<LayoutBody>,
) -> Result<Json<Layout>, AppError> {
    let to = body.destination;
    to.check().map_err(AppError::BadRequest)?;
    let library = state.libraries.owned(ctx.owner, &to).await?;
    let exclusions = Exclusions::new(&library.exclusions);
    let start: Vec<String> = to.folder.split('/').map(String::from).collect();
    let start = if to.folder.is_empty() { vec![] } else { start };
    let mut counts = BTreeMap::from([(start.clone(), 0)]);
    let mut excluded_by = None;
    for group in body.groups {
        let folder = to
            .folder_for(&group.folder, group.date)
            .map_err(AppError::BadRequest)?;
        for extension in &group.extensions {
            let name = format!("photo.{extension}");
            if FileKind::of(&name) == FileKind::Sidecar {
                continue;
            }
            let photo = to.immich_path(&folder, &name);
            excluded_by = excluded_by.or_else(|| exclusions.excluding(&photo).map(String::from));
        }
        for depth in start.len()..folder.len() {
            counts.entry(folder[..depth].to_vec()).or_default();
        }
        *counts.entry(folder).or_default() += group.count;
    }
    let root = local_root(&state, &library, &to)?;
    let folders = tokio::task::spawn_blocking(move || {
        let to_folder = |(parts, count): (Vec<String>, u32)| {
            let below: Vec<&str> = parts.iter().map(String::as_str).collect();
            Ok(LayoutFolder {
                new: !safe_path::join(&root, &below)?.is_dir(),
                path: parts.join("/"),
                count,
            })
        };
        counts
            .into_iter()
            .map(to_folder)
            .collect::<std::io::Result<Vec<_>>>()
    });
    Ok(Json(Layout {
        folders: folders
            .await
            .map_err(|error| AppError::internal("layout", &error))?
            .map_err(|error| AppError::BadRequest(error.to_string()))?,
        excluded_by,
    }))
}

pub async fn open(
    state: &AppState,
    ctx: &AuthCtx,
    to: &Destination,
    files: &[NewImportFile],
) -> Result<PathBuf, AppError> {
    let mut library = state.libraries.owned(ctx.owner, to).await?;
    let exclusions = Exclusions::new(&library.exclusions);
    for file in files {
        let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
        let parts = to
            .folder_for(folder, taken_on(file))
            .map_err(AppError::BadRequest)?;
        if FileKind::of(name) != FileKind::Sidecar
            && let Some(pattern) = exclusions.excluding(&to.immich_path(&parts, name))
        {
            return Err(AppError::BadRequest(format!(
                "Immich would leave out {name}: this library excludes {pattern}"
            )));
        }
    }
    if let Err(error) = state.libraries.sample(&ctx.immich, &mut library).await {
        tracing::warn!(%error, library = %library.id, "find known photos of a library");
    }
    library.paths.retain(|path| *path == to.root);
    match state.libraries.check(&library).await.first() {
        Some(PathStatus::Ready { .. }) => local_root(state, &library, to),
        _ => Err(AppError::BadRequest(
            "The library's folder is not ready. Check it again.".into(),
        )),
    }
}

fn local_root(
    state: &AppState,
    library: &ExternalLibrary,
    to: &Destination,
) -> Result<PathBuf, AppError> {
    let root = library.paths.iter().find(|path| **path == to.root);
    root.and_then(|root| state.libraries.local(root))
        .ok_or_else(|| AppError::BadRequest("the library's path is not absolute".into()))
}

fn taken_on(file: &NewImportFile) -> Option<NaiveDate> {
    let taken: NaiveDateTime = file.captured_at.as_deref()?.parse().ok()?;
    Some(taken.date())
}
