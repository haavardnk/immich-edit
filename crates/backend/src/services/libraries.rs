mod check;
mod exclusions;
mod mounts;
mod path_map;
pub mod place;
mod store;
pub mod watching;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

pub use check::PathStatus;
pub use exclusions::Exclusions;
pub use path_map::PathMap;
pub use store::{LibraryStore, LibraryStoreError};
use watching::Watched;

use crate::error::AppError;
use crate::immich::{ImmichClient, ImmichResult};
use crate::services::imports::Destination;
use crate::services::keyed_lock::{KeyedGuard, KeyedLocks};
use crate::services::render::RenderIdentity;
use check::{Known, check_path};

const SAMPLES: usize = 5;
const SEARCH_SIZE: u32 = 1000;
const SEARCH_PAGES: u32 = 5;
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct ExternalLibrary {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub name: String,
    pub paths: Vec<String>,
    pub exclusions: Vec<String>,
    pub samples: Option<Vec<Sample>>,
    pub confirmed: bool,
}

#[derive(Clone)]
pub struct Libraries {
    store: LibraryStore,
    map: PathMap,
    data_dir: PathBuf,
    writing: KeyedLocks<PathBuf>,
    watched: Watched<(ImmichClient, RenderIdentity)>,
}

impl Libraries {
    pub fn new(store: LibraryStore, map: PathMap, data_dir: PathBuf) -> Self {
        Self {
            store,
            map,
            data_dir,
            writing: KeyedLocks::default(),
            watched: Watched::default(),
        }
    }

    pub fn store(&self) -> &LibraryStore {
        &self.store
    }

    pub fn local(&self, path: &str) -> Option<PathBuf> {
        self.map.local(Path::new(path))
    }

    pub async fn lock_folder(&self, folder: PathBuf) -> KeyedGuard<PathBuf> {
        self.writing.lock(folder).await
    }

    pub fn watched(&self) -> &Watched<(ImmichClient, RenderIdentity)> {
        &self.watched
    }

    pub async fn owned(
        &self,
        owner: Uuid,
        destination: &Destination,
    ) -> Result<ExternalLibrary, AppError> {
        let libraries = self.store.list().await?;
        libraries
            .into_iter()
            .find(|library| {
                library.id == destination.library
                    && library.owner_id == owner
                    && library.paths.contains(&destination.root)
            })
            .ok_or_else(|| AppError::BadRequest("the external library was not found".into()))
    }

    pub async fn refresh(&self, immich: &ImmichClient) -> Result<(), AppError> {
        let libraries = immich.libraries().await?;
        let owners: HashSet<Uuid> = libraries.iter().map(|library| library.owner_id).collect();
        let names = join_all(owners.into_iter().map(|id| immich.user(id))).await;
        let names: HashMap<Uuid, String> = names
            .into_iter()
            .flatten()
            .map(|user| (user.id, user.name))
            .collect();
        Ok(self.store.replace(&libraries, &names).await?)
    }

    pub async fn sample(
        &self,
        immich: &ImmichClient,
        library: &mut ExternalLibrary,
    ) -> Result<(), AppError> {
        let samples = known_photos(immich, library).await?;
        self.store.set_samples(library.id, &samples).await?;
        library.samples = Some(samples);
        Ok(())
    }

    pub async fn check(&self, library: &ExternalLibrary) -> Vec<PathStatus> {
        join_all(library.paths.iter().map(|path| {
            let (path, map, data_dir) = (path.clone(), self.map.clone(), self.data_dir.clone());
            let (samples, confirmed) = (library.samples.clone(), library.confirmed);
            let checked = tokio::task::spawn_blocking(move || {
                let known = Known {
                    samples: samples.as_deref(),
                    confirmed,
                };
                check_path(&path, &map, &data_dir, &known)
            });
            async move {
                match tokio::time::timeout(CHECK_TIMEOUT, checked).await {
                    Ok(Ok(status)) => status,
                    Ok(Err(error)) => PathStatus::Failed {
                        message: error.to_string(),
                    },
                    Err(_) => PathStatus::Failed {
                        message: "The folder did not answer in time.".into(),
                    },
                }
            }
        }))
        .await
    }
}

async fn known_photos(
    immich: &ImmichClient,
    library: &ExternalLibrary,
) -> ImmichResult<Vec<Sample>> {
    let mut found: Vec<Vec<Sample>> = vec![Vec::new(); library.paths.len()];
    for page in 1..=SEARCH_PAGES {
        let body = json!({
            "libraryId": library.id,
            "withExif": true,
            "size": SEARCH_SIZE,
            "page": page,
        });
        let assets = immich.search_metadata(&body).await?;
        for asset in assets.items {
            let size = asset.exif_info.and_then(|exif| exif.file_size_in_byte);
            let (Some(path), Some(size)) = (asset.original_path, size) else {
                continue;
            };
            let home = library
                .paths
                .iter()
                .position(|root| Path::new(&path).starts_with(root));
            if let Some(samples) = home.map(|index| &mut found[index])
                && samples.len() < SAMPLES
            {
                samples.push(Sample { path, size });
            }
        }
        if assets.next_page.is_none() || found.iter().all(|samples| samples.len() == SAMPLES) {
            break;
        }
    }
    Ok(found.concat())
}
