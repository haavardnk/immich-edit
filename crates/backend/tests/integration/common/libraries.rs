use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use immich_edit_backend::services::libraries::{Libraries, LibraryStore};
use immich_edit_backend::state::AppState;
use serde_json::{Value, json};
use uuid::Uuid;
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use super::{TEST_API_KEY, member_user_id, test_state, test_user_id};

pub const ARCHIVE: Uuid = Uuid::from_u128(0xa1);
pub const FAMILY: Uuid = Uuid::from_u128(0xb2);

pub fn library(id: Uuid, owner: Uuid, name: &str, paths: &[&str]) -> Value {
    json!({
        "id": id,
        "ownerId": owner,
        "name": name,
        "assetCount": 0,
        "importPaths": paths,
        "exclusionPatterns": [],
    })
}

pub async fn mock_libraries(server: &MockServer, libraries: Value) {
    Mock::given(method("GET"))
        .and(path("/api/libraries"))
        .and(header("x-api-key", TEST_API_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(libraries))
        .mount(server)
        .await;
    for (id, name) in [(test_user_id(), "Admin"), (member_user_id(), "Member")] {
        Mock::given(method("GET"))
            .and(path(format!("/api/users/{id}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "id": id, "name": name })),
            )
            .mount(server)
            .await;
    }
}

pub async fn mock_photos(server: &MockServer, key: &str, id: Uuid, photos: &[(&str, u64)]) {
    let items: Vec<Value> = photos
        .iter()
        .map(|(path, size)| {
            json!({
                "id": Uuid::new_v4(),
                "originalFileName": "a.jpg",
                "originalPath": path,
                "exifInfo": { "fileSizeInByte": size },
            })
        })
        .collect();
    Mock::given(method("POST"))
        .and(path("/api/search/metadata"))
        .and(header("x-api-key", key))
        .and(body_partial_json(json!({ "libraryId": id })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "assets": { "items": items, "total": items.len(), "count": items.len(), "nextPage": null }
        })))
        .mount(server)
        .await;
}

pub async fn state_with_folders(server: &MockServer) -> (AppState, PathBuf) {
    let mut state = test_state(server).await;
    let root = tempfile::tempdir().unwrap().keep();
    for folder in ["archive", "family"] {
        std::fs::create_dir(root.join(folder)).unwrap();
    }
    std::fs::write(root.join("archive/a.jpg"), b"12345").unwrap();
    std::fs::write(root.join("family/b.jpg"), b"1234567").unwrap();
    state.libraries = Libraries::new(
        LibraryStore::new(state.edits.pool()),
        format!("/mnt={}", root.display()).parse().unwrap(),
        state.config.data_dir.clone(),
    );
    (state, root)
}

#[derive(Clone)]
pub struct ScannedFolder {
    local: PathBuf,
    scanned: Arc<AtomicBool>,
    refuses: Arc<AtomicBool>,
}

impl ScannedFolder {
    pub async fn start(server: &MockServer, library: Uuid, local: &Path) -> Self {
        let folder = Self {
            local: local.to_path_buf(),
            scanned: Arc::default(),
            refuses: Arc::default(),
        };
        for (verb, route) in [
            ("POST", format!("/api/libraries/{library}/scan")),
            ("GET", "/api/view/folder".into()),
        ] {
            Mock::given(method(verb))
                .and(path(route))
                .respond_with(folder.clone())
                .mount(server)
                .await;
        }
        folder
    }

    pub fn refuse_requests(&self) {
        self.refuses.store(true, Ordering::SeqCst);
    }

    pub fn scan(&self) {
        self.scanned.store(true, Ordering::SeqCst);
    }

    pub fn asset_id(name: &str) -> Uuid {
        let mut bytes = [7; 16];
        for (at, byte) in name.bytes().enumerate() {
            bytes[at % 16] ^= byte.rotate_left(at as u32);
        }
        uuid::Builder::from_random_bytes(bytes).into_uuid()
    }
}

impl Respond for ScannedFolder {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        if request.method.as_str() == "POST" {
            if self.refuses.load(Ordering::SeqCst) {
                return ResponseTemplate::new(403).set_body_json(json!({ "message": "Forbidden" }));
            }
            self.scan();
            return ResponseTemplate::new(204);
        }
        let (_, folder) = request
            .url
            .query_pairs()
            .find(|(key, _)| key == "path")
            .unwrap();
        let below = folder.trim_start_matches("/mnt").trim_start_matches('/');
        let entries = std::fs::read_dir(self.local.join(below))
            .into_iter()
            .flatten();
        let assets: Vec<Value> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| self.scanned.load(Ordering::SeqCst) && !name.ends_with(".xmp"))
            .map(|name| {
                json!({
                    "id": Self::asset_id(&name),
                    "originalFileName": name,
                    "originalPath": format!("{folder}/{name}"),
                })
            })
            .collect();
        ResponseTemplate::new(200).set_body_json(assets)
    }
}
