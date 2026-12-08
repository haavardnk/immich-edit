use std::collections::HashMap;

use chrono::{DateTime, Duration, TimeZone, Utc};
use immich_edit_backend::asset_key::AssetKey;
use immich_edit_backend::services::edits_store::EditWrite;
use immich_edit_backend::services::orphan_sweep::{SweepReport, sweep};
use immich_edit_backend::state::AppState;
use raw_pipeline::edit_manifest::EditManifest;
use raw_pipeline::edits::Edits;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::common::*;

#[derive(Clone, Copy)]
enum Answer {
    Owned,
    Shared,
    Gone,
    GoneNotFound,
    ReplacedByOther,
    Locked,
    Failing,
}

fn day(n: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 1, 3, 0, 0).unwrap() + Duration::days(n)
}

fn checksum(id: Uuid) -> String {
    format!("sum-{id}")
}

fn read_response(id: Uuid, answer: Answer) -> ResponseTemplate {
    let owner = match answer {
        Answer::Shared => member_user_id(),
        _ => test_user_id(),
    };
    match answer {
        Answer::Owned | Answer::Shared => {
            ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id": id,
                "ownerId": owner,
                "checksum": checksum(id),
                "originalFileName": "DSC0001.ARW",
                "type": "IMAGE",
            }))
        }
        Answer::Gone | Answer::Locked | Answer::ReplacedByOther => ResponseTemplate::new(400)
            .set_body_json(serde_json::json!({
                "message": "Not found or no asset.read access",
                "error": "Bad Request",
                "statusCode": 400,
            })),
        Answer::GoneNotFound => ResponseTemplate::new(404),
        Answer::Failing => ResponseTemplate::new(409),
    }
}

fn upload_check(answers: HashMap<String, (Uuid, Answer)>) -> impl Fn(&Request) -> ResponseTemplate {
    move |request: &Request| {
        let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        let results: Vec<serde_json::Value> = body["assets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|asset| {
                let sum = asset["checksum"].as_str().unwrap();
                match answers.get(sum) {
                    Some((id, Answer::Locked | Answer::Owned | Answer::Shared)) => {
                        serde_json::json!({
                            "id": asset["id"], "action": "reject", "reason": "duplicate",
                            "assetId": id, "isTrashed": false,
                        })
                    }
                    Some((_, Answer::ReplacedByOther)) => {
                        serde_json::json!({
                            "id": asset["id"], "action": "reject", "reason": "duplicate",
                            "assetId": Uuid::new_v4(), "isTrashed": false,
                        })
                    }
                    _ => serde_json::json!({ "id": asset["id"], "action": "accept" }),
                }
            })
            .collect();
        ResponseTemplate::new(200).set_body_json(serde_json::json!({ "results": results }))
    }
}

async fn immich(server: &MockServer, answers: &[(Uuid, Answer)]) {
    server.reset().await;
    mock_me(server, test_user_id(), true).await;
    for (id, answer) in answers {
        Mock::given(method("GET"))
            .and(path(format!("/api/assets/{id}")))
            .respond_with(read_response(*id, *answer))
            .mount(server)
            .await;
    }
    let by_checksum = answers
        .iter()
        .map(|(id, answer)| (checksum(*id), (*id, *answer)))
        .collect();
    Mock::given(method("POST"))
        .and(path("/api/assets/bulk-upload-check"))
        .respond_with(upload_check(by_checksum))
        .mount(server)
        .await;
}

fn write() -> EditWrite<'static> {
    let mut edits = Edits::default();
    edits.basic.exposure_ev = 1.0;
    EditWrite {
        manifest: EditManifest::from_edits(&edits),
        ..Default::default()
    }
}

async fn edit(state: &AppState, source: Uuid) {
    state
        .edits
        .put(test_user_id(), AssetKey::master(source), write())
        .await
        .unwrap();
}

async fn edited(state: &AppState, source: Uuid) -> bool {
    state
        .edits
        .edited_sources(test_user_id())
        .await
        .unwrap()
        .contains(&source)
}

fn report(checked: usize, marked: usize, collected: usize) -> SweepReport {
    SweepReport {
        checked,
        marked,
        collected,
    }
}

async fn sweeping(sources: &[Uuid]) -> (MockServer, AppState) {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    seed_session(&server, &state).await;
    for source in sources {
        edit(&state, *source).await;
    }
    (server, state)
}

#[tokio::test]
async fn an_owned_photo_gone_for_thirty_days_loses_its_local_data() {
    let [owned, shared, unseen, kept, missing] = [(); 5].map(|_| Uuid::new_v4());
    let (server, state) = sweeping(&[owned, shared, unseen, kept, missing]).await;
    let seen = [
        (owned, Answer::Owned),
        (shared, Answer::Shared),
        (unseen, Answer::Gone),
        (kept, Answer::Owned),
        (missing, Answer::Owned),
    ];
    immich(&server, &seen).await;
    assert_eq!(sweep(&state, day(0)).await, report(5, 0, 0));

    let gone = [
        (owned, Answer::Gone),
        (shared, Answer::Gone),
        (unseen, Answer::Gone),
        (kept, Answer::Owned),
        (missing, Answer::GoneNotFound),
    ];
    immich(&server, &gone).await;
    assert_eq!(sweep(&state, day(1)).await, report(5, 2, 0));
    assert_eq!(sweep(&state, day(30)).await, report(5, 0, 0));
    assert!(edited(&state, owned).await);
    assert_eq!(sweep(&state, day(31)).await, report(5, 0, 2));

    assert!(!edited(&state, owned).await);
    assert!(!edited(&state, missing).await);
    for source in [shared, unseen, kept] {
        assert!(edited(&state, source).await);
    }
    assert_eq!(sweep(&state, day(90)).await, report(3, 0, 0));
}

#[tokio::test]
async fn a_photo_in_the_locked_folder_keeps_its_data() {
    let source = Uuid::new_v4();
    let (server, state) = sweeping(&[source]).await;
    immich(&server, &[(source, Answer::Owned)]).await;
    sweep(&state, day(0)).await;
    immich(&server, &[(source, Answer::Locked)]).await;
    assert_eq!(sweep(&state, day(1)).await, report(1, 0, 0));
    assert_eq!(sweep(&state, day(60)).await, report(1, 0, 0));
    assert!(edited(&state, source).await);
}

#[tokio::test]
async fn a_photo_that_returns_starts_its_grace_again() {
    let source = Uuid::new_v4();
    let (server, state) = sweeping(&[source]).await;
    immich(&server, &[(source, Answer::Owned)]).await;
    sweep(&state, day(0)).await;
    immich(&server, &[(source, Answer::Gone)]).await;
    sweep(&state, day(1)).await;
    immich(&server, &[(source, Answer::Owned)]).await;
    sweep(&state, day(20)).await;
    immich(&server, &[(source, Answer::Gone)]).await;
    assert_eq!(sweep(&state, day(40)).await, report(1, 1, 0));
    assert!(edited(&state, source).await);
}

#[tokio::test]
async fn a_copy_of_a_deleted_photo_is_collected_with_it() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    seed_session(&server, &state).await;
    let source = Uuid::new_v4();
    let copy = state
        .edits
        .create_copy(test_user_id(), source, Some("Warm"))
        .await
        .unwrap();
    state
        .edits
        .put(test_user_id(), copy.id, write())
        .await
        .unwrap();
    immich(&server, &[(source, Answer::Owned)]).await;
    sweep(&state, day(0)).await;
    immich(&server, &[(source, Answer::Gone)]).await;
    sweep(&state, day(1)).await;
    assert_eq!(sweep(&state, day(31)).await, report(1, 0, 1));
    assert!(
        state
            .edits
            .get(test_user_id(), copy.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        state
            .edits
            .list_copies(test_user_id(), source)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn a_failed_check_holds_every_mark_and_collection() {
    let [gone, failing] = [(); 2].map(|_| Uuid::new_v4());
    let (server, state) = sweeping(&[gone, failing]).await;
    immich(&server, &[(gone, Answer::Owned), (failing, Answer::Owned)]).await;
    sweep(&state, day(0)).await;
    immich(&server, &[(gone, Answer::Gone), (failing, Answer::Gone)]).await;
    sweep(&state, day(1)).await;

    immich(&server, &[(gone, Answer::Gone), (failing, Answer::Failing)]).await;
    assert_eq!(sweep(&state, day(40)).await, report(2, 0, 0));
    assert!(edited(&state, gone).await);

    server.reset().await;
    mock_me(&server, test_user_id(), true).await;
    for id in [gone, failing] {
        Mock::given(method("GET"))
            .and(path(format!("/api/assets/{id}")))
            .respond_with(read_response(id, Answer::Gone))
            .mount(&server)
            .await;
    }
    Mock::given(method("POST"))
        .and(path("/api/assets/bulk-upload-check"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    assert_eq!(sweep(&state, day(41)).await, report(2, 0, 0));
    assert!(edited(&state, gone).await);
}

#[tokio::test]
async fn a_duplicate_under_another_id_still_counts_as_gone() {
    let source = Uuid::new_v4();
    let (server, state) = sweeping(&[source]).await;
    immich(&server, &[(source, Answer::Owned)]).await;
    sweep(&state, day(0)).await;
    immich(&server, &[(source, Answer::ReplacedByOther)]).await;
    assert_eq!(sweep(&state, day(1)).await, report(1, 1, 0));
    assert_eq!(sweep(&state, day(31)).await, report(1, 0, 1));
    assert!(!edited(&state, source).await);
}

#[tokio::test]
async fn nothing_is_checked_without_a_session_that_is_still_the_owner() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let source = Uuid::new_v4();
    edit(&state, source).await;
    immich(&server, &[(source, Answer::Gone)]).await;
    assert_eq!(sweep(&state, day(0)).await, SweepReport::default());

    seed_session(&server, &state).await;
    server.reset().await;
    mock_me(&server, member_user_id(), false).await;
    assert_eq!(sweep(&state, day(0)).await, SweepReport::default());
}
