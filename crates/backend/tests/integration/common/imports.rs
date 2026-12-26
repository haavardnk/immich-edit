use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use immich_edit_backend::services::export::BatchExecutor;
use immich_edit_backend::services::job_runner::JobRunner;
use immich_edit_backend::state::AppState;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, Request as Received, Respond, ResponseTemplate};

use super::{body_bytes, send_json, test_user_id};

pub async fn create_import(app: &axum::Router, body: Value) -> String {
    let (status, body) = send_json(app, "POST", "/api/imports", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().unwrap().to_string()
}

pub async fn send_chunk(
    app: &axum::Router,
    file: &str,
    offset: u64,
    bytes: &[u8],
    sha1: &str,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("PUT")
        .uri(format!("/api/imports/{file}?offset={offset}"))
        .header("x-chunk-sha1", sha1)
        .body(Body::from(bytes.to_vec()))
        .unwrap();
    let resp = app.clone().oneshot(request).await.unwrap();
    let status = resp.status();
    let body = serde_json::from_slice(&body_bytes(resp).await).unwrap_or(Value::Null);
    (status, body)
}

pub async fn append_chunk(
    app: &axum::Router,
    file: &str,
    offset: u64,
    bytes: &[u8],
) -> (StatusCode, Value) {
    send_chunk(app, file, offset, bytes, &hex::encode(Sha1::digest(bytes))).await
}

#[derive(Debug, Clone)]
pub struct Stored {
    pub id: Uuid,
    pub name: String,
    pub trashed: bool,
    pub sidecar: bool,
}

#[derive(Default)]
struct Library {
    assets: HashMap<String, Stored>,
    refuse: Option<(String, u16)>,
    signed_out: bool,
    corrupt: bool,
}

#[derive(Clone, Default)]
pub struct FakeImmich(Arc<Mutex<Library>>);

impl FakeImmich {
    pub async fn start(server: &MockServer) -> Self {
        let fake = Self::default();
        for (verb, route) in [
            ("POST", "/api/assets"),
            ("POST", "/api/assets/bulk-upload-check"),
            ("GET", "/api/users/me"),
        ] {
            Mock::given(method(verb))
                .and(path(route))
                .respond_with(fake.clone())
                .mount(server)
                .await;
        }
        Mock::given(method("PUT"))
            .and(path_regex("^/api/albums/[^/]+/assets$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/stacks"))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({
                "id": Uuid::nil(), "primaryAssetId": Uuid::nil(), "assets": []
            })))
            .mount(server)
            .await;
        fake
    }

    pub fn hold(&self, content: &[u8], trashed: bool) -> Uuid {
        let id = Uuid::new_v4();
        let stored = Stored {
            id,
            name: "held".into(),
            trashed,
            sidecar: false,
        };
        self.lock()
            .assets
            .insert(hex::encode(Sha1::digest(content)), stored);
        id
    }

    pub fn refuse(&self, name: &str, status: u16) {
        self.lock().refuse = Some((name.into(), status));
    }

    pub fn accept_all(&self) {
        self.lock().refuse = None;
    }

    pub fn sign_out(&self, signed_out: bool) {
        self.lock().signed_out = signed_out;
    }

    pub fn corrupt_uploads(&self) {
        self.lock().corrupt = true;
    }

    pub fn stored(&self, content: &[u8]) -> Option<Stored> {
        self.lock()
            .assets
            .get(&hex::encode(Sha1::digest(content)))
            .cloned()
    }

    pub fn count(&self) -> usize {
        self.lock().assets.len()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Library> {
        self.0.lock().unwrap()
    }
}

fn part<'a>(body: &'a [u8], name: &str) -> Option<(&'a [u8], &'a [u8])> {
    let find = |from: usize, needle: &[u8]| {
        body[from..]
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|at| from + at)
    };
    let head = find(0, format!("name=\"{name}\"").as_bytes())?;
    let start = find(head, b"\r\n\r\n")? + 4;
    let end = find(start, b"\r\n--")?;
    Some((&body[head..start], &body[start..end]))
}

fn after_name(body: &[u8]) -> &[u8] {
    let marker = b"name=\"filename\"";
    let at = body.windows(marker.len()).position(|w| w == marker);
    at.map_or(&[], |at| &body[at..])
}

impl Respond for FakeImmich {
    fn respond(&self, request: &Received) -> ResponseTemplate {
        let mut library = self.lock();
        if library.signed_out {
            return ResponseTemplate::new(401);
        }
        match request.url.path() {
            "/api/users/me" => ResponseTemplate::new(200).set_body_json(json!({
                "id": test_user_id(), "email": "a@example.net", "name": "A", "isAdmin": true,
                "quotaSizeInBytes": 1000, "quotaUsageInBytes": 100
            })),
            "/api/assets/bulk-upload-check" => {
                let body: Value = request.body_json().unwrap();
                let results: Vec<Value> = body["assets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(
                        |asked| match library.assets.get(asked["checksum"].as_str().unwrap()) {
                            Some(stored) => json!({
                                "id": asked["id"], "action": "reject", "reason": "duplicate",
                                "assetId": stored.id, "isTrashed": stored.trashed
                            }),
                            None => json!({ "id": asked["id"], "action": "accept" }),
                        },
                    )
                    .collect();
                ResponseTemplate::new(200).set_body_json(json!({ "results": results }))
            }
            _ => {
                let name = part(&request.body, "filename").unwrap().1;
                let name = String::from_utf8(name.to_vec()).unwrap();
                if let Some((_, status)) = library.refuse.as_ref().filter(|(n, _)| *n == name) {
                    return ResponseTemplate::new(*status);
                }
                if part(after_name(&request.body), "sidecarData").is_some() {
                    return ResponseTemplate::new(400)
                        .set_body_json(json!({ "message": "Unsupported file type" }));
                }
                let content = part(&request.body, "assetData").unwrap().1;
                let sha1 = if library.corrupt {
                    "damaged".into()
                } else {
                    hex::encode(Sha1::digest(content))
                };
                let id = Uuid::new_v4();
                let sidecar = part(&request.body, "sidecarData").is_some();
                library.assets.insert(
                    sha1,
                    Stored {
                        id,
                        name,
                        trashed: false,
                        sidecar,
                    },
                );
                ResponseTemplate::new(201).set_body_json(json!({ "id": id, "status": "created" }))
            }
        }
    }
}

pub struct RunningJobs(tokio::sync::watch::Sender<bool>);

impl Drop for RunningJobs {
    fn drop(&mut self) {
        let _ = self.0.send(true);
    }
}

pub fn run_jobs(state: &AppState) -> RunningJobs {
    let (stop, stopped) = tokio::sync::watch::channel(false);
    let executor = Arc::new(BatchExecutor::new(state.clone()));
    tokio::spawn(JobRunner::new(state.jobs.clone(), executor, 1).run(stopped));
    RunningJobs(stop)
}

pub async fn import_when(
    app: &axum::Router,
    id: &str,
    what: &str,
    done: impl Fn(&Value) -> bool,
) -> Value {
    for _ in 0..200 {
        let (_, body) = send_json(app, "GET", &format!("/api/imports/{id}"), None).await;
        if done(&body) {
            return body;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the import never reached: {what}");
}
