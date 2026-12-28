use crate::common::*;
use axum::http::StatusCode;
use immich_edit_backend::services::auth_store::AuthKind;
use immich_edit_backend::services::job_store::JobSignIn;
use immich_edit_backend::state::AppState;
use raw_pipeline::edit_manifest::EditManifest;
use raw_pipeline::edits::Edits;
use serde_json::{Value, json};
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn stage(app: &axum::Router, id: &str, files: &[&[u8]]) {
    for (position, bytes) in files.iter().enumerate() {
        let (status, body) = append_chunk(app, &format!("{id}/files/{position}"), 0, bytes).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
}

fn all_sent(import: &Value) -> bool {
    import["sent"] == import["total"]
}

async fn job_of(app: &axum::Router, import: &Value) -> Value {
    let job = import["job_id"].as_str().unwrap();
    send_json(app, "GET", &format!("/api/jobs/{job}"), None)
        .await
        .1
}

async fn job_when(app: &axum::Router, import: &Value, status: &str) -> Value {
    for _ in 0..200 {
        let job = job_of(app, import).await;
        if job["job"]["status"] == status {
            return job;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!(
        "the job never became {status}: {}",
        job_of(app, import).await
    );
}

fn staged_files(state: &AppState, id: &str) -> usize {
    let folder = state
        .config
        .data_dir
        .join("imports")
        .join(test_user_id().to_string())
        .join(id);
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

async fn bodies(server: &MockServer, at: &str) -> Vec<Value> {
    let received = server.received_requests().await.unwrap();
    received
        .iter()
        .filter(|request| request.url.path() == at)
        .map(|request| request.body_json().unwrap())
        .collect()
}

#[tokio::test]
async fn a_shot_arrives_named_stacked_and_in_its_album() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let id = create_import(
        &app,
        json!({
            "files": [
                { "path": "D/1.JPG", "size": 3, "captured_at": "2026-05-04T23:10:00" },
                { "path": "D/1.CR3", "size": 3, "captured_at": "2026-05-04T23:10:00" },
                { "path": "D/1.xmp", "size": 3 },
            ],
            "options": {
                "album_ids": [album_id()],
                "filename_template": "{date}_{seq}",
                "pairs": "stack",
            },
        }),
    )
    .await;
    stage(&app, &id, &[b"jpg", b"raw", b"xmp"]).await;

    let import = import_when(&app, &id, "all sent", all_sent).await;
    let job = job_when(&app, &import, "completed").await;
    assert_eq!(job["items"][0]["result"]["warnings"], json!([]), "{job}");
    assert_eq!(job["items"][0]["result"]["status"], "created");
    let (jpg, raw) = (
        immich.stored(b"jpg").unwrap(),
        immich.stored(b"raw").unwrap(),
    );
    assert_eq!(
        (jpg.name.as_str(), jpg.sidecar),
        ("2026-05-04_1.JPG", false)
    );
    assert_eq!((raw.name.as_str(), raw.sidecar), ("2026-05-04_1.CR3", true));
    let stacks = bodies(&server, "/api/stacks").await;
    assert_eq!(stacks, [json!({ "assetIds": [raw.id, jpg.id] })]);
    let album = bodies(&server, &format!("/api/albums/{}/assets", album_id())).await;
    assert_eq!(album, [json!({ "ids": [jpg.id, raw.id] })]);
    assert_eq!(staged_files(&state, &id), 0);
    assert_eq!(state.imports.store().reserved().await.unwrap().size, 0);
}

#[tokio::test]
async fn a_photo_already_in_immich_is_not_uploaded_again() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let held = immich.hold(b"abc", false);
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    stage(&app, &id, &[b"abc"]).await;

    let import = import_when(&app, &id, "sent", all_sent).await;
    assert_eq!(import["files"][0]["asset_id"], json!(held));
    assert_eq!(import["files"][0]["added"], false);
    assert_eq!(immich.count(), 1);
}

#[tokio::test]
async fn a_trashed_photo_is_restored_only_when_chosen() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    immich.hold(b"abc", true);
    let chosen = immich.hold(b"def", true);
    Mock::given(method("POST"))
        .and(path("/api/trash/restore/assets"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "count": 1 })))
        .mount(&server)
        .await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let files = json!([
        { "path": "1.CR3", "size": 3 },
        { "path": "2.CR3", "size": 3, "restore": true },
    ]);
    let id = create_import(&app, json!({ "files": files })).await;
    stage(&app, &id, &[b"abc", b"def"]).await;

    let import = import_when(&app, &id, "one sent", |i| i["sent"] == 1).await;
    let job = job_when(&app, &import, "completed").await;
    let error = job["items"][0]["error"].as_str().unwrap();
    assert!(
        error.starts_with("1.CR3: it is in the Immich trash"),
        "{error}"
    );
    assert_eq!(staged_files(&state, &id), 1);
    let restored = bodies(&server, "/api/trash/restore/assets").await;
    assert_eq!(restored, [json!({ "ids": [chosen] })]);
}

#[tokio::test]
async fn a_refused_file_stays_staged_until_it_can_be_sent() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    immich.refuse("1.MOV", 413);
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let files = json!([{ "path": "1.MOV", "size": 3 }, { "path": "2.MOV", "size": 3 }]);
    let id = create_import(&app, json!({ "files": files })).await;
    stage(&app, &id, &[b"abc", b"def"]).await;
    let import = import_when(&app, &id, "one sent", |i| i["sent"] == 1).await;
    let job = job_when(&app, &import, "completed").await;
    let error = job["items"][0]["error"].as_str().unwrap();
    assert!(error.contains("upload limit of a proxy"), "{error}");
    assert_eq!(staged_files(&state, &id), 1);

    state.jobs.clear_finished(test_user_id()).await.unwrap();
    immich.accept_all();
    let (status, _) = send_json(&app, "POST", &format!("/api/imports/{id}/resume"), None).await;
    assert_eq!(status, StatusCode::OK);
    import_when(&app, &id, "all sent", all_sent).await;
    assert_eq!((staged_files(&state, &id), immich.count()), (0, 2));
}

#[tokio::test]
async fn a_file_immich_did_not_store_intact_is_kept() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    immich.corrupt_uploads();
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    stage(&app, &id, &[b"abc"]).await;
    let import = import_when(&app, &id, "staged", |i| i["staged"] == 1).await;
    let job = job_when(&app, &import, "failed").await;
    let error = job["items"][0]["error"].as_str().unwrap();
    assert!(error.contains("did not confirm"), "{error}");
    assert_eq!(staged_files(&state, &id), 1);
}

#[tokio::test]
async fn a_lost_sign_in_pauses_the_import_and_a_new_one_continues_it() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    immich.sign_out(true);
    let _jobs = run_jobs(&state);
    stage(&app, &id, &[b"abc"]).await;
    let import = import_when(&app, &id, "paused", |i| i["paused"] == true).await;
    let job = job_of(&app, &import).await;
    assert_eq!(
        (&job["job"]["failed"], &job["items"][0]["status"]),
        (&json!(0), &json!("pending"))
    );

    immich.sign_out(false);
    state
        .jobs
        .resume_imports(JobSignIn {
            owner: test_user_id(),
            server_epoch: state.instance.get().await.unwrap().server_epoch,
            session_id: Uuid::new_v4(),
            cred: TEST_API_KEY.as_bytes(),
            auth_kind: AuthKind::ApiKey,
        })
        .await
        .unwrap();
    import_when(&app, &id, "all sent", all_sent).await;
}

#[tokio::test]
async fn signing_out_keeps_the_import_and_signing_in_resumes_it() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    stage(&app, &id, &[b"abc"]).await;
    let (status, _) = send_json(&app, "POST", "/api/auth/logout", None).await;
    assert_eq!(status, StatusCode::OK);
    let _jobs = run_jobs(&state);
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    assert_eq!(immich.count(), 0);

    let login = json!({ "api_key": TEST_API_KEY });
    let (status, body) = send_json(&app, "POST", "/api/auth/login/api-key", Some(login)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let app = seed_and_wrap(&server, state).await;
    import_when(&app, &id, "all sent", all_sent).await;
}

#[tokio::test]
async fn an_expired_session_drops_the_sign_in_of_its_import() {
    let server = MockServer::start().await;
    FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    sqlx::query("UPDATE sessions SET expires_at = '2020-01-01T00:00:00+00:00'")
        .execute(&state.edits.pool())
        .await
        .unwrap();
    state.auth.cleanup_expired().await.unwrap();
    let app = seed_and_wrap(&server, state).await;
    import_when(&app, &id, "paused", |i| i["paused"] == true).await;
}

#[tokio::test]
async fn a_restart_sends_only_what_is_left() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let files = json!([{ "path": "1.CR3", "size": 3 }, { "path": "2.CR3", "size": 3 }]);
    let id = create_import(&app, json!({ "files": files })).await;
    stage(&app, &id, &[b"abc"]).await;
    let jobs = run_jobs(&state);
    import_when(&app, &id, "one sent", |i| i["sent"] == 1).await;
    drop(jobs);

    append_chunk(&app, &format!("{id}/files/1"), 0, b"def").await;
    let _jobs = run_jobs(&state);
    import_when(&app, &id, "all sent", all_sent).await;
    let uploads = server.received_requests().await.unwrap();
    let uploads = uploads
        .iter()
        .filter(|r| r.url.path() == "/api/assets")
        .count();
    assert_eq!((uploads, immich.count()), (2, 2));
}

#[tokio::test]
async fn discarding_keeps_the_record_of_sent_files() {
    let server = MockServer::start().await;
    FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let files = json!([{ "path": "1.CR3", "size": 3 }, { "path": "2.CR3", "size": 3 }]);
    let id = create_import(&app, json!({ "files": files })).await;
    stage(&app, &id, &[b"abc"]).await;
    let import = import_when(&app, &id, "one sent", |i| i["sent"] == 1).await;
    let (status, _) = send_json(&app, "DELETE", &format!("/api/imports/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, left) = send_json(&app, "GET", &format!("/api/imports/{id}"), None).await;
    assert_eq!((&left["total"], &left["sent"]), (&json!(1), &json!(1)));
    let (_, listed) = send_json(&app, "GET", "/api/imports", None).await;
    assert_eq!(listed, json!([]));
    assert_eq!(job_of(&app, &import).await["job"]["status"], "cancelled");
}

#[tokio::test]
async fn files_over_the_quota_are_refused_before_copying() {
    let server = MockServer::start().await;
    FakeImmich::start(&server).await;
    let app = test_app(&server).await;
    let body = json!({ "files": [{ "path": "1.MOV", "size": 901 }] });
    let (status, body) = send_json(&app, "POST", "/api/imports", Some(body)).await;
    assert_eq!(
        (status, &body["code"]),
        (StatusCode::INSUFFICIENT_STORAGE, &json!("quota_full"))
    );
}

#[tokio::test]
async fn known_photos_come_from_immich_and_from_past_imports() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let external = Uuid::new_v4();
    let found = |id: Uuid, name: &str, taken: &str| {
        json!({
            "id": id, "originalFileName": name, "ownerId": test_user_id(), "type": "IMAGE",
            "isTrashed": true, "localDateTime": taken, "exifInfo": { "fileSizeInByte": 5 }
        })
    };
    Mock::given(method("POST"))
        .and(path("/api/search/metadata"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "assets": { "items": [
            found(external, "img_9.cr3", "2026-05-04T21:00:00.000Z"),
            found(Uuid::new_v4(), "IMG_8.CR3", "2020-05-04T21:00:00.000Z"),
        ], "nextPage": null } })),
        )
        .mount(&server)
        .await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let past = json!({ "path": "D/1.CR3", "size": 3, "captured_at": "2026-05-04T10:00:00" });
    let options = json!({ "filename_template": "trip_{seq}" });
    let id = create_import(&app, json!({ "files": [past], "options": options })).await;
    stage(&app, &id, &[b"abc"]).await;
    import_when(&app, &id, "sent", all_sent).await;

    let at = "2026-05-04T23:00:00";
    let files = json!([
        past,
        { "path": "D/IMG_9.CR3", "size": 5, "captured_at": at },
        { "path": "D/IMG_8.CR3", "size": 5, "captured_at": at },
        { "path": "D/IMG_9.CR3", "size": 6, "captured_at": at },
    ]);
    let body = json!({ "files": files });
    let (status, known) = send_json(&app, "POST", "/api/imports/known", Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{known}");
    let sent = immich.stored(b"abc").unwrap().id;
    assert_eq!(
        known,
        json!([
            { "asset_id": sent, "trashed": false },
            { "asset_id": external, "trashed": true },
            null,
            null,
        ])
    );
}

#[tokio::test]
async fn a_preset_develops_only_new_photos_even_off_the_list() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    let held = immich.hold(b"abc", false);
    let started = std::time::Instant::now();
    Mock::given(method("GET"))
        .and(wiremock::matchers::path_regex("^/api/assets/[^/]+$"))
        .respond_with(move |request: &wiremock::Request| {
            let read = started.elapsed() > std::time::Duration::from_secs(3);
            let id = request.url.path().rsplit('/').next().unwrap().to_string();
            ResponseTemplate::new(200).set_body_json(json!({
                "id": id, "originalFileName": "1.CR3", "type": "IMAGE",
                "width": read.then_some(10)
            }))
        })
        .mount(&server)
        .await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let mut warm = Edits::default();
    warm.basic.exposure_ev = 1.0;
    let preset = json!({ "name": "Warm", "manifest": EditManifest::from_edits(&warm) });
    let (status, preset) = send_json(&app, "POST", "/api/presets", Some(preset)).await;
    assert!(status.is_success(), "{preset}");
    let id = create_import(
        &app,
        json!({
            "files": [{ "path": "1.CR3", "size": 3 }, { "path": "2.CR3", "size": 3 }],
            "options": { "preset": { "id": preset["id"], "amount": 100.0 } },
        }),
    )
    .await;
    stage(&app, &id, &[b"abc", b"def"]).await;
    let import = import_when(&app, &id, "all sent", all_sent).await;
    let (status, _) = send_json(&app, "DELETE", &format!("/api/imports/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let job = job_when(&app, &import, "completed").await;
    assert_eq!(job["items"][1]["result"]["warnings"], json!([]), "{job}");
    assert!(job["items"][1]["attempts"].as_i64().unwrap() > 1, "{job}");
    let new = immich.stored(b"def").unwrap().id;
    let edits = |id: Uuid| state.edits.get(test_user_id(), id.into());
    assert!(edits(new).await.unwrap().is_some());
    assert!(edits(held).await.unwrap().is_none());
}

#[tokio::test]
async fn a_sidecar_immich_did_not_take_is_kept() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    immich.hold(b"abc", false);
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let files = json!([
        { "path": "1.CR3", "size": 3 }, { "path": "1.xmp", "size": 3 },
        { "path": "2.CR3", "size": 3 }, { "path": "2.xmp", "size": 3 },
        { "path": "2.CR3.xmp", "size": 3 },
    ]);
    let id = create_import(&app, json!({ "files": files })).await;
    stage(&app, &id, &[b"abc", b"x-1", b"def", b"x-2", b"x-3"]).await;
    let import = import_when(&app, &id, "three sent", |i| i["sent"] == 3).await;
    let job = job_when(&app, &import, "failed").await;
    for (item, name) in [(0, "1.xmp"), (1, "2.xmp")] {
        let error = job["items"][item]["error"].as_str().unwrap();
        assert!(
            error.starts_with(&format!("{name}: Immich takes one sidecar")),
            "{error}"
        );
    }
    assert_eq!(staged_files(&state, &id), 2);
    assert!(immich.stored(b"def").unwrap().sidecar);
}

#[tokio::test]
async fn a_refused_photo_that_arrives_another_way_is_not_ours() {
    let server = MockServer::start().await;
    let immich = FakeImmich::start(&server).await;
    immich.refuse("1.CR3", 413);
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let _jobs = run_jobs(&state);
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    stage(&app, &id, &[b"abc"]).await;
    let import = import_when(&app, &id, "staged", |i| i["staged"] == 1).await;
    job_when(&app, &import, "failed").await;
    immich.hold(b"abc", false);
    send_json(&app, "POST", &format!("/api/imports/{id}/resume"), None).await;
    let import = import_when(&app, &id, "all sent", all_sent).await;
    assert_eq!(import["files"][0]["added"], false);
}

#[tokio::test]
async fn an_abandoned_import_closes_its_job() {
    let server = MockServer::start().await;
    FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    let (_, import) = send_json(&app, "GET", &format!("/api/imports/{id}"), None).await;
    let later = chrono::Utc::now() + chrono::Duration::days(15);
    assert_eq!(state.imports.sweep(later).await.unwrap().imports, 1);
    assert_eq!(job_of(&app, &import).await["job"]["status"], "cancelled");
    let job = import["job_id"].as_str().unwrap().parse().unwrap();
    assert!(state.jobs.job_credential(job).await.unwrap().is_none());
}

#[tokio::test]
async fn resuming_twice_leaves_one_open_job() {
    let server = MockServer::start().await;
    FakeImmich::start(&server).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    let id = create_import(&app, json!({ "files": [{ "path": "1.CR3", "size": 3 }] })).await;
    let (_, import) = send_json(&app, "GET", &format!("/api/imports/{id}"), None).await;
    let first = import["job_id"].as_str().unwrap().parse().unwrap();
    state.jobs.cancel_job(first).await.unwrap();
    let uri = format!("/api/imports/{id}/resume");
    let (a, b) = tokio::join!(
        send_json(&app, "POST", &uri, None),
        send_json(&app, "POST", &uri, None)
    );
    assert_eq!((a.0, b.0), (StatusCode::OK, StatusCode::OK));
    let jobs = state.jobs.list_jobs(test_user_id(), 10).await.unwrap();
    assert_eq!(jobs.len(), 2);
    let _jobs = run_jobs(&state);
    stage(&app, &id, &[b"abc"]).await;
    import_when(&app, &id, "all sent", all_sent).await;
}
