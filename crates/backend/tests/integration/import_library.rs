use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::common::*;
use axum::http::StatusCode;
use immich_edit_backend::services::imports::{ImportStaging, ImportStore};
use immich_edit_backend::state::AppState;
use serde_json::{Value, json};
use uuid::Uuid;
use wiremock::MockServer;

struct Setup {
    server: MockServer,
    state: AppState,
    app: axum::Router,
    archive: PathBuf,
    scanned: ScannedFolder,
}

async fn setup() -> Setup {
    let server = MockServer::start().await;
    FakeImmich::start(&server).await;
    let (state, root) = state_with_folders(&server).await;
    let mut archive = library(ARCHIVE, test_user_id(), "Archive", &["/mnt/archive"]);
    archive["exclusionPatterns"] = json!(["**/Raw/**"]);
    mock_libraries(&server, json!([archive])).await;
    mock_photos(&server, TEST_API_KEY, ARCHIVE, &[("/mnt/archive/a.jpg", 5)]).await;
    let scanned = ScannedFolder::start(&server, ARCHIVE, &root).await;
    let app = seed_and_wrap(&server, state.clone()).await;
    send_json(&app, "POST", "/api/libraries/check", None).await;
    Setup {
        server,
        state,
        app,
        archive: root.join("archive"),
        scanned,
    }
}

fn to(folder: &str, organize: &str) -> Value {
    json!({
        "library": ARCHIVE,
        "root": "/mnt/archive",
        "folder": folder,
        "organize": organize,
        "date_folders": "{yyyy}/{yyyy}-{mm}-{dd}",
    })
}

fn file(path: &str) -> Value {
    json!({
        "path": path,
        "size": 3,
        "captured_at": "2026-05-04T23:10:00",
        "modified_at": "2026-05-04T21:10:00Z",
    })
}

async fn stage(app: &axum::Router, id: &str, files: &[&[u8]]) {
    for (position, bytes) in files.iter().enumerate() {
        let (status, body) = append_chunk(app, &format!("{id}/files/{position}"), 0, bytes).await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }
    let (status, _) = send_json(app, "POST", &format!("/api/imports/{id}/finish"), None).await;
    assert_eq!(status, StatusCode::OK);
}

fn all_sent(import: &Value) -> bool {
    import["sent"] == import["total"]
}

fn all_arrived(import: &Value) -> bool {
    all_sent(import) && import["waiting"] == 0
}

fn tree(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        if entry.file_type().unwrap().is_dir() {
            let below = tree(&entry.path());
            found.extend(below.into_iter().map(|path| format!("{name}/{path}")));
        } else {
            found.push(name);
        }
    }
    found.sort();
    found
}

async fn requests(server: &MockServer, at: &str) -> Vec<Value> {
    let received = server.received_requests().await.unwrap();
    received
        .iter()
        .filter(|request| request.url.path() == at)
        .map(|request| request.body_json().unwrap_or(Value::Null))
        .collect()
}

#[tokio::test]
async fn a_shot_lands_in_the_shown_folder_and_gets_its_album_after_the_scan() {
    let Setup {
        server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let _jobs = run_jobs(&state);
    let (status, layout) = send_json(
        &app,
        "POST",
        "/api/imports/layout",
        Some(json!({
            "destination": to("Norway", "date"),
            "groups": [{ "folder": "D", "date": "2026-05-04", "count": 1, "extensions": ["cr3"] }],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{layout}");
    assert_eq!(
        layout,
        json!({
            "folders": [
                { "path": "Norway", "count": 0, "new": true },
                { "path": "Norway/2026", "count": 0, "new": true },
                { "path": "Norway/2026/2026-05-04", "count": 1, "new": true },
            ],
            "excluded_by": null,
        })
    );

    let options = json!({ "destination": to("Norway", "date"), "album_ids": [album_id()] });
    let files = json!([file("D/1.CR3"), file("D/1.JPG"), file("D/1.xmp")]);
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    stage(&app, &id, &[b"raw", b"jpg", b"xmp"]).await;
    let import = import_when(&app, &id, "arrived in immich", all_arrived).await;

    let day = "Norway/2026/2026-05-04";
    let expected = ["1.CR3", "1.JPG", "1.xmp"].map(|name| format!("{day}/{name}"));
    assert_eq!(
        tree(&archive),
        [&expected[..], &["a.jpg".to_string()]].concat()
    );
    let raw = std::fs::metadata(archive.join(day).join("1.CR3")).unwrap();
    let taken = SystemTime::UNIX_EPOCH + Duration::from_secs(1_777_929_000);
    assert_eq!(raw.modified().unwrap(), taken);
    let scans = requests(&server, &format!("/api/libraries/{ARCHIVE}/scan")).await;
    assert_eq!(scans.len(), 1);
    let ids = ["1.CR3", "1.JPG"].map(ScannedFolder::asset_id);
    let album = requests(&server, &format!("/api/albums/{}/assets", album_id())).await;
    assert_eq!(album, [json!({ "ids": ids })]);
    assert_eq!(
        requests(&server, "/api/stacks").await,
        [json!({ "assetIds": ids })]
    );
    assert_eq!(import["library_root"], "/mnt/archive");
    assert_eq!(import["files"][0]["asset_id"], json!(ids[0]));
    assert_eq!(requests(&server, "/api/assets").await.len(), 0);

    let renamed = json!([file("D/1.CR3")]);
    let (_, known) = send_json(
        &app,
        "POST",
        "/api/imports/known",
        Some(json!({ "files": renamed })),
    )
    .await;
    assert_eq!(known[0]["asset_id"], json!(ids[0]));
}

#[tokio::test]
async fn taken_names_get_a_number_and_the_same_file_is_not_written_twice() {
    let Setup {
        server: _server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    std::fs::write(archive.join("1.JPG"), b"old").unwrap();
    std::fs::write(archive.join("2.JPG"), b"two").unwrap();
    let _jobs = run_jobs(&state);
    let files = json!([
        file("A/1.CR3"),
        file("A/1.JPG"),
        file("B/1.CR3"),
        file("B/1.JPG"),
        file("A/2.JPG")
    ]);
    let options = json!({ "destination": to("", "flat") });
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    stage(&app, &id, &[b"ra1", b"jp1", b"ra2", b"jp2", b"two"]).await;
    let import = import_when(&app, &id, "all written", all_sent).await;

    assert_eq!(
        tree(&archive),
        [
            "1-1.CR3", "1-1.JPG", "1-2.CR3", "1-2.JPG", "1.JPG", "2.JPG", "a.jpg"
        ]
    );
    let read = |name: &str| std::fs::read(archive.join(name)).unwrap();
    assert_eq!(read("1.JPG"), b"old");
    assert_eq!(read("1-1.CR3")[2], read("1-1.JPG")[2]);
    assert_eq!(import["files"][4]["added"], false);
    assert_eq!(import["files"][0]["added"], true);
}

#[tokio::test]
async fn a_file_renamed_before_a_crash_is_not_written_again() {
    let Setup {
        server: _server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let options = json!({ "destination": to("", "flat") });
    let files = json!([file("A/1.CR3"), file("A/1.JPG")]);
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    stage(&app, &id, &[b"raw", b"jpg"]).await;
    let import: Uuid = id.parse().unwrap();
    let store = state.imports.store();
    store
        .aim(import, 0, "/mnt/archive/1.CR3", true)
        .await
        .unwrap();
    store
        .aim(import, 1, "/mnt/archive/1.JPG", true)
        .await
        .unwrap();
    let staging = archive.join(".immich-edit").join(&id);
    std::fs::rename(staging.join("0.part"), archive.join("1.CR3")).unwrap();
    std::fs::write(archive.join("1.JPG"), b"").unwrap();

    let _jobs = run_jobs(&state);
    let import = import_when(&app, &id, "all arrived", all_arrived).await;

    assert_eq!(tree(&archive), ["1.CR3", "1.JPG", "a.jpg"]);
    assert_eq!(std::fs::read(archive.join("1.JPG")).unwrap(), b"jpg");
    assert_eq!(import["files"][0]["added"], true);
    assert!(!archive.join(".immich-edit").exists());
}

#[tokio::test]
async fn library_files_wait_on_the_disk_of_the_library() {
    let Setup {
        server,
        mut state,
        archive,
        app: _,
        scanned: _,
    } = setup().await;
    let store = ImportStore::new(state.edits.pool());
    state.imports = ImportStaging::new(&state.config.data_dir, 1, store).unwrap();
    let app = seed_and_wrap(&server, state.clone()).await;
    let options = json!({ "destination": to("", "flat") });
    let mut large = file("A/2.MOV");
    large["size"] = json!(5000);
    let files = json!([file("A/1.CR3"), large]);
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    let staging = archive.join(".immich-edit").join(&id);
    for position in 0..2 {
        let (status, body) = append_chunk(&app, &format!("{id}/files/{position}"), 0, b"raw").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(staging.join(format!("{position}.part")).exists());
    }
    assert_eq!(state.imports.store().reserved().await.unwrap().size, 0);

    let (status, _) = send_json(&app, "DELETE", &format!("/api/imports/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!archive.join(".immich-edit").exists());
    assert_eq!(tree(&archive), ["a.jpg"]);

    std::fs::write(archive.join(".immich-edit"), b"in the way").unwrap();
    let body = json!({ "files": files, "options": options });
    let (status, _) = send_json(&app, "POST", "/api/imports", Some(body)).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let (_, imports) = send_json(&app, "GET", "/api/imports", None).await;
    assert_eq!(imports, json!([]));
}

#[tokio::test]
async fn imports_that_would_miss_the_library_are_refused() {
    let Setup {
        server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let (_, member) = two_owner_routers(&server, state).await;
    let create = async |app: &axum::Router, destination: Value| {
        let body = json!({ "files": [file("A/1.CR3")], "options": { "destination": destination } });
        let (status, body) = send_json(app, "POST", "/api/imports", Some(body)).await;
        (status, body["message"].as_str().unwrap_or("").to_string())
    };
    let mut other_root = to("", "flat");
    other_root["root"] = json!("/mnt/family");
    for (destination, reason) in [
        (to("../family", "flat"), "can't be a folder"),
        (to(".hidden", "flat"), "can't be a folder"),
        (to("raw", "flat"), "excludes **/Raw/**"),
        (other_root, "not found"),
    ] {
        let (status, message) = create(&app, destination).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(message.contains(reason), "{message}");
    }
    let (status, message) = create(&member, to("", "flat")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(message.contains("not found"), "{message}");

    std::fs::rename(archive.join("a.jpg"), archive.join("b.jpg")).unwrap();
    let (status, message) = create(&app, to("", "flat")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(message.contains("not ready"), "{message}");
    assert_eq!(tree(&archive), ["b.jpg"]);
}

#[tokio::test]
async fn photos_are_found_later_when_only_an_admin_may_start_a_scan() {
    let Setup {
        server: _server,
        state,
        app,
        archive,
        scanned,
    } = setup().await;
    scanned.refuse_requests();
    let _jobs = run_jobs(&state);
    let options = json!({ "destination": to("", "flat") });
    let files = json!([file("A/1.CR3"), file("A/1.xmp")]);
    let create = json!({ "files": files, "options": options });
    let id = create_import(&app, create.clone()).await;
    stage(&app, &id, &[b"raw", b"xmp"]).await;
    let import = import_when(&app, &id, "written", all_sent).await;
    assert_eq!(import["waiting"], 1);
    scanned.scan();
    import_when(&app, &id, "found by the scan of immich", all_arrived).await;

    std::fs::write(archive.join("1.xmp"), b"rated in immich").unwrap();
    let id = create_import(&app, create).await;
    stage(&app, &id, &[b"raw", b"xmp"]).await;
    let import = import_when(&app, &id, "written again", all_sent).await;
    assert_eq!(import["files"][0]["added"], false);
    assert_eq!(tree(&archive), ["1.CR3", "1.xmp", "a.jpg"]);
    let sidecar = std::fs::read(archive.join("1.xmp")).unwrap();
    assert_eq!(sidecar, b"rated in immich");
}

async fn resume(app: &axum::Router, id: &str) {
    let (status, body) = send_json(app, "POST", &format!("/api/imports/{id}/resume"), None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

async fn failed_item(app: &axum::Router, import: &Value) -> String {
    let job = import["job_id"].as_str().unwrap();
    for _ in 0..100 {
        let (_, job) = send_json(app, "GET", &format!("/api/jobs/{job}"), None).await;
        if let Some(error) = job["items"][0]["error"].as_str() {
            return error.to_string();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the item never failed");
}

#[tokio::test]
async fn a_half_written_shot_waits_for_its_other_files() {
    let Setup {
        server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let options = json!({ "destination": to("", "flat"), "album_ids": [album_id()] });
    let files = json!([file("A/1.CR3"), file("A/1.JPG"), file("A/1.xmp")]);
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    stage(&app, &id, &[b"raw", b"jpg", b"xmp"]).await;
    let staging = archive.join(".immich-edit").join(&id);
    let aside = archive.parent().unwrap().join("aside");
    std::fs::rename(staging.join("1.part"), &aside).unwrap();

    let _jobs = run_jobs(&state);
    let import = import_when(&app, &id, "raw written", |import| import["sent"] == 1).await;
    failed_item(&app, &import).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let (_, import) = send_json(&app, "GET", &format!("/api/imports/{id}"), None).await;
    assert_eq!(import["files"][0]["asset_id"], Value::Null);
    let album = format!("/api/albums/{}/assets", album_id());
    assert_eq!(requests(&server, &album).await.len(), 0);

    std::fs::rename(&aside, staging.join("1.part")).unwrap();
    std::fs::write(archive.join("1.JPG"), b"of someone else").unwrap();
    resume(&app, &id).await;
    let import = import_when(&app, &id, "all arrived", all_arrived).await;
    assert_eq!(
        tree(&archive),
        ["1-1.JPG", "1.CR3", "1.JPG", "1.xmp", "a.jpg"]
    );
    let ids = ["1.CR3", "1-1.JPG"].map(ScannedFolder::asset_id);
    assert_eq!(import["files"][1]["asset_id"], json!(ids[1]));
    assert_eq!(requests(&server, &album).await, [json!({ "ids": ids })]);
    assert_eq!(
        requests(&server, "/api/stacks").await,
        [json!({ "assetIds": ids })]
    );
}

#[tokio::test]
async fn a_sidecar_that_came_too_late_is_kept_not_dropped() {
    let Setup {
        server: _server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let options = json!({ "destination": to("", "flat") });
    let files = json!([file("A/1.CR3"), file("A/1.xmp")]);
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    stage(&app, &id, &[b"raw", b"xmp"]).await;
    let part = archive.join(".immich-edit").join(&id).join("1.part");
    let aside = archive.parent().unwrap().join("aside");
    std::fs::rename(&part, &aside).unwrap();
    let _jobs = run_jobs(&state);
    let import = import_when(&app, &id, "raw written", |import| import["sent"] == 1).await;
    failed_item(&app, &import).await;

    std::fs::rename(&aside, &part).unwrap();
    std::fs::write(archive.join("1.xmp"), b"rated in immich").unwrap();
    resume(&app, &id).await;
    let (_, import) = send_json(&app, "GET", &format!("/api/imports/{id}"), None).await;
    let error = failed_item(&app, &import).await;
    assert!(error.contains("Another sidecar"), "{error}");
    assert_eq!(std::fs::read(&part).unwrap(), b"xmp");
    let sidecar = std::fs::read(archive.join("1.xmp")).unwrap();
    assert_eq!(sidecar, b"rated in immich");
}

fn photo_by(artist: &str) -> Vec<u8> {
    let artist = format!("{artist}\0");
    let mut tiff = b"II*\0\x08\0\0\0\x01\0\x3b\x01\x02\0".to_vec();
    tiff.extend((artist.len() as u32).to_le_bytes());
    tiff.extend([26, 0, 0, 0, 0, 0, 0, 0]);
    tiff.extend(artist.as_bytes());
    tiff
}

#[tokio::test]
async fn a_credit_goes_beside_each_photo_that_lacks_it() {
    let Setup {
        server: _server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let _jobs = run_jobs(&state);
    std::fs::write(archive.join("2.JPG.xmp"), b"left behind").unwrap();
    let options = json!({
        "destination": to("", "flat"), "creator": "Kari & Ola", "copyright": "(c) Kari",
    });
    let names = ["1.CR3", "1.JPG", "1.xmp", "2.JPG", "3.MP4", "4.DNG"];
    let files: Vec<Value> = names
        .iter()
        .map(|name| file(&format!("A/{name}")))
        .collect();
    let own = photo_by("Camera Owner");
    let bytes: [&[u8]; 6] = [b"raw", b"jpg", b"xmp", b"two", b"mov", &own];
    let mut files = json!(files);
    files[5]["size"] = json!(own.len());
    let body = json!({ "files": files, "options": options });
    let id = create_import(&app, body.clone()).await;
    stage(&app, &id, &bytes).await;
    import_when(&app, &id, "written", all_sent).await;

    let written = [
        "1.CR3",
        "1.JPG",
        "1.JPG.xmp",
        "1.xmp",
        "2-1.JPG",
        "2-1.JPG.xmp",
        "2.JPG.xmp",
        "3.MP4",
        "4.DNG",
        "4.DNG.xmp",
        "a.jpg",
    ];
    assert_eq!(tree(&archive), written);
    let text = |name: &str| std::fs::read_to_string(archive.join(name)).unwrap();
    assert_eq!(text("1.xmp"), "xmp");
    assert_eq!(text("2.JPG.xmp"), "left behind");
    assert!(text("1.JPG.xmp").contains("Kari &amp; Ola"));
    assert!(text("1.JPG.xmp").contains("(c) Kari"));
    assert!(!text("4.DNG.xmp").contains("dc:creator"));
    assert!(text("4.DNG.xmp").contains("(c) Kari"));
    assert_eq!(std::fs::read(archive.join("4.DNG")).unwrap(), own);

    std::fs::write(archive.join("1.JPG.xmp"), b"tagged by immich").unwrap();
    let id = create_import(&app, body).await;
    stage(&app, &id, &bytes).await;
    import_when(&app, &id, "written again", all_sent).await;
    assert_eq!(text("1.JPG.xmp"), "tagged by immich");
    assert_eq!(tree(&archive), written);
}

#[tokio::test]
async fn discarding_the_rest_still_asks_for_a_scan() {
    let Setup {
        server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let _jobs = run_jobs(&state);
    let options = json!({ "destination": to("", "flat"), "album_ids": [album_id()] });
    let files = json!([file("A/1.CR3"), file("A/2.CR3")]);
    let id = create_import(&app, json!({ "files": files, "options": options })).await;
    let (status, _) = append_chunk(&app, &format!("{id}/files/0"), 0, b"raw").await;
    assert_eq!(status, StatusCode::OK);
    import_when(&app, &id, "first written", |import| import["sent"] == 1).await;
    let (status, _) = send_json(&app, "DELETE", &format!("/api/imports/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let album = format!("/api/albums/{}/assets", album_id());
    for _ in 0..100 {
        if !requests(&server, &album).await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let ids = json!([ScannedFolder::asset_id("1.CR3")]);
    assert_eq!(requests(&server, &album).await, [json!({ "ids": ids })]);
    assert_eq!(tree(&archive), ["1.CR3", "a.jpg"]);
}

#[tokio::test]
async fn two_imports_into_one_folder_share_no_name() {
    let Setup {
        server: _server,
        state,
        app,
        archive,
        scanned: _,
    } = setup().await;
    let mut ids = Vec::new();
    for bytes in [b"ra1", b"ra2", b"ra3"] {
        let options = json!({ "destination": to("", "flat") });
        let files = json!([file("A/1.CR3")]);
        let id = create_import(&app, json!({ "files": files, "options": options })).await;
        stage(&app, &id, &[bytes]).await;
        ids.push(id);
    }
    let _first = run_jobs(&state);
    let _second = run_jobs(&state);
    for id in &ids {
        import_when(&app, id, "written", all_sent).await;
    }
    assert_eq!(tree(&archive), ["1-1.CR3", "1-2.CR3", "1.CR3", "a.jpg"]);
}
