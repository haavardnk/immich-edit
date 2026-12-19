use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use immich_edit_backend::services::hdr_scan::HdrScanner;
use immich_edit_backend::state::AppState;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use crate::common::*;

const MOST_READ: usize = 1 << 20;

struct Photo {
    id: Uuid,
    name: &'static str,
    mime: &'static str,
    fixture: &'static str,
}

fn photo(name: &'static str, mime: &'static str, fixture: &'static str) -> Photo {
    Photo {
        id: Uuid::new_v4(),
        name,
        mime,
        fixture,
    }
}

type Reads = Arc<Mutex<Vec<(Uuid, usize)>>>;

struct Originals {
    files: HashMap<Uuid, Vec<u8>>,
    reads: Reads,
}

impl Respond for Originals {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let id: Uuid = request
            .url
            .path()
            .split('/')
            .nth(3)
            .unwrap()
            .parse()
            .unwrap();
        let file = &self.files[&id];
        let end = request
            .headers
            .get("range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("bytes=0-"))
            .map_or(file.len() - 1, |end| end.parse::<usize>().unwrap())
            .min(file.len() - 1);
        self.reads.lock().unwrap().push((id, end + 1));
        ResponseTemplate::new(206)
            .insert_header(
                "content-range",
                format!("bytes 0-{end}/{}", file.len()).as_str(),
            )
            .set_body_bytes(file[..=end].to_vec())
    }
}

struct Library {
    first: Vec<Value>,
    added: Vec<Value>,
}

impl Respond for Library {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let body: Value = request.body_json().unwrap();
        let items = if body.get("createdAfter").is_some() {
            &self.added
        } else {
            &self.first
        };
        ResponseTemplate::new(200).set_body_json(json!({
            "assets": { "items": items, "count": items.len(), "total": items.len(), "nextPage": null }
        }))
    }
}

struct Details(HashMap<Uuid, &'static str>);

impl Respond for Details {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let id: Uuid = request
            .url
            .path()
            .split('/')
            .nth(3)
            .unwrap()
            .parse()
            .unwrap();
        ResponseTemplate::new(200).set_body_json(json!({
            "id": id,
            "originalFileName": self.0[&id],
            "type": "IMAGE",
            "ownerId": test_user_id(),
            "updatedAt": "2026-12-01T00:00:00Z",
            "checksum": format!("sum-{id}")
        }))
    }
}

fn summary(photo: &Photo) -> Value {
    json!({
        "id": photo.id,
        "originalFileName": photo.name,
        "originalMimeType": photo.mime,
        "type": "IMAGE"
    })
}

async fn mount(server: &MockServer, first: &[&Photo], added: &[&Photo]) -> Reads {
    let reads = Reads::default();
    let all = || first.iter().chain(added);
    Mock::given(method("GET"))
        .and(path_regex(r"^/api/assets/[0-9a-f-]+/original$"))
        .respond_with(Originals {
            files: all().map(|p| (p.id, raw_fixture(p.fixture))).collect(),
            reads: reads.clone(),
        })
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path_regex(r"^/api/assets/[0-9a-f-]+$"))
        .respond_with(Details(all().map(|p| (p.id, p.name)).collect()))
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/search/metadata"))
        .respond_with(Library {
            first: first.iter().map(|p| summary(p)).collect(),
            added: added.iter().map(|p| summary(p)).collect(),
        })
        .mount(server)
        .await;
    reads
}

async fn hdr_files(app: &axum::Router) -> Value {
    let resp = app.clone().oneshot(get("/api/hdr-files")).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    body_json(resp).await
}

async fn scanned(app: &axum::Router) -> BTreeSet<Uuid> {
    let first = hdr_files(app).await;
    assert_eq!(first["scanning"], true, "the first list starts a scan");
    for _ in 0..500 {
        let listed = hdr_files(app).await;
        if listed["scanning"] == false {
            return serde_json::from_value(listed["ids"].clone()).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the scan never finished");
}

fn read_ids(reads: &Reads) -> Vec<Uuid> {
    reads.lock().unwrap().iter().map(|(id, _)| *id).collect()
}

async fn fresh_scanner(server: &MockServer, state: &AppState) -> axum::Router {
    let mut state = state.clone();
    state.hdr_scan = HdrScanner::default();
    seed_and_wrap(server, state).await
}

#[tokio::test]
async fn a_scan_reads_only_file_heads_and_lists_the_hdr_files() {
    let server = MockServer::start().await;
    let gain_jpeg = photo("PXL_1.jpg", "image/jpeg", "seine_sdr_gainmap_srgb.jpg");
    let iphone = photo("IMG_1.HEIC", "image/heic", "pug.heic");
    let sdr = photo("paris.jpg", "image/jpeg", "paris_lightroom.jpg");
    let raw = photo("DJI.DNG", "image/x-adobe-dng", "DJI_FC7303_16-9.dng");
    let pq = photo("pq.heic", "image/heic", "imageio_pq.heic");
    let reads = mount(&server, &[&gain_jpeg, &iphone, &sdr, &raw], &[&pq]).await;
    let state = test_state(&server).await;
    let app = seed_and_wrap(&server, state.clone()).await;

    let found = scanned(&app).await;
    assert_eq!(found, BTreeSet::from([gain_jpeg.id, iphone.id]));
    assert!(!read_ids(&reads).contains(&raw.id), "a raw is never read");
    let iphone_file = raw_fixture(iphone.fixture).len();
    for &(id, read) in reads.lock().unwrap().iter() {
        assert!(read <= MOST_READ, "{id}: read {read} bytes");
        if id == iphone.id {
            assert!(read < iphone_file, "the heic was read whole");
        }
    }
    let again = hdr_files(&app).await;
    assert_eq!(
        again["scanning"], false,
        "a second list soon after scans nothing"
    );

    let probed = read_ids(&reads).len();
    let later = fresh_scanner(&server, &state).await;
    let found = scanned(&later).await;
    assert_eq!(found, BTreeSet::from([gain_jpeg.id, iphone.id, pq.id]));
    let new_reads = read_ids(&reads).split_off(probed);
    assert!(
        !new_reads.is_empty() && new_reads.iter().all(|id| *id == pq.id),
        "the later scan read {new_reads:?}"
    );
}

#[tokio::test]
async fn hdr_files_get_hdr_thumbnails_and_the_edits_list_names_hdr() {
    let server = MockServer::start().await;
    let gain_jpeg = photo("PXL_1.jpg", "image/jpeg", "seine_sdr_gainmap_srgb.jpg");
    let iphone = photo("IMG_1.HEIC", "image/heic", "pug.heic");
    let sdr = photo("paris.jpg", "image/jpeg", "paris_lightroom.jpg");
    mount(&server, &[&gain_jpeg, &iphone, &sdr], &[]).await;
    let app = test_app(&server).await;
    scanned(&app).await;

    let thumb = |id: Uuid| format!("/api/assets/{id}/hdr-thumb?size=256");
    let resp = app.clone().oneshot(get(&thumb(sdr.id))).await.unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::NOT_FOUND,
        "sdr files have no hdr thumb"
    );
    let resp = app
        .clone()
        .oneshot(get(&thumb(gain_jpeg.id)))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let etag = header_str(&resp, "etag").expect("etag");
    let bytes = body_bytes(resp).await;
    assert!(
        bytes.windows(4).any(|w| w == b"MPF\0"),
        "the thumb carries a gain map"
    );
    let mut cached = get(&thumb(gain_jpeg.id));
    cached
        .headers_mut()
        .insert("if-none-match", etag.parse().unwrap());
    let resp = app.clone().oneshot(cached).await.unwrap();
    assert_eq!(resp.status(), StatusCode::NOT_MODIFIED);

    put_edits(&app, gain_jpeg.id, exposure_manifest(0.5)).await;
    put_edits(&app, sdr.id, exposure_manifest(0.5)).await;
    put_edits(
        &app,
        iphone.id,
        json!({ "schema_version": 2, "ops": { "hdr": { "enabled": false } } }),
    )
    .await;
    let resp = app.clone().oneshot(get("/api/edits")).await.unwrap();
    let listed = body_json(resp).await;
    let hdr: HashMap<Uuid, Option<bool>> = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["id"].as_str().unwrap().parse().unwrap(),
                item.get("hdr").map(|hdr| hdr.as_bool().unwrap()),
            )
        })
        .collect();
    assert_eq!(
        hdr,
        HashMap::from([
            (gain_jpeg.id, Some(true)),
            (sdr.id, None),
            (iphone.id, None)
        ])
    );
}
