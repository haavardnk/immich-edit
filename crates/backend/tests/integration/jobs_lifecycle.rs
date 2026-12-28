use crate::common::*;
use axum::http::StatusCode;
use immich_edit_backend::services::export::{BatchExecutor, DOWNLOAD_ZIP_KIND};
use immich_edit_backend::services::job_runner::JobExecutor;
use immich_edit_backend::services::job_store::{JobItemStatus, JobLane, JobStatus};
use serde_json::json;
use tower::ServiceExt;
use wiremock::{MockServer, ResponseTemplate};

#[tokio::test]
async fn a_restart_requeues_running_work() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let job = JobSeed::new(DOWNLOAD_ZIP_KIND).create(&state, &token).await;

    let item = claim_next(&state).await;
    assert_eq!(item.status, JobItemStatus::Running);
    assert_eq!(
        state.jobs.get_job(job.id).await.unwrap().unwrap().status,
        JobStatus::Running
    );

    assert_eq!(state.jobs.requeue_running().await.unwrap(), 1);

    assert_eq!(
        state.jobs.get_job(job.id).await.unwrap().unwrap().status,
        JobStatus::Pending
    );
    assert_eq!(
        state.jobs.list_items(job.id).await.unwrap()[0].status,
        JobItemStatus::Pending
    );
    assert!(
        state
            .jobs
            .claim_next_item(JobLane::Render)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn a_lagged_event_stream_still_reports_the_latest_state() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let job = JobSeed::new(DOWNLOAD_ZIP_KIND).create(&state, &token).await;
    let app = wrap_auth(router(state.clone()), token.clone());
    let res = app.oneshot(events_request(job.id)).await.unwrap();
    let mut body = res.into_body();
    assert_eq!(next_job_event(&mut body).await["status"], "pending");

    assert!(state.jobs.cancel_job(job.id).await.unwrap());
    for _ in 0..300 {
        JobSeed::new(DOWNLOAD_ZIP_KIND).create(&state, &token).await;
    }

    assert_eq!(next_job_event(&mut body).await["status"], "cancelled");
}

#[tokio::test]
async fn a_zip_item_reports_metadata_warnings() {
    let server = MockServer::start().await;
    mock_original_with(
        &server,
        asset_id(),
        ResponseTemplate::new(200)
            .insert_header("content-type", "image/jpeg")
            .set_body_bytes(plain_jpeg()),
    )
    .await;
    mock_asset_detail(&server).await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let job = JobSeed::new(DOWNLOAD_ZIP_KIND).create(&state, &token).await;
    let item = claim_next(&state).await;

    let result = BatchExecutor::new(state).execute(job, item).await.unwrap();

    if result["warnings"] != json!(["Camera details not copied: no readable EXIF in the original"])
    {
        panic!("result {result}");
    }
}

#[tokio::test]
async fn an_unfinished_zip_job_has_no_download() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let job = JobSeed::new(DOWNLOAD_ZIP_KIND).create(&state, &token).await;
    let app = wrap_auth(router(state), token);

    let res = app.oneshot(download_request(job.id)).await.unwrap();

    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    assert_eq!(body_json(res).await["message"], "job not complete");
}

#[tokio::test]
async fn another_kind_of_job_has_no_download() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let token = seed_session(&server, &state).await;
    let job = JobSeed::new("export").create(&state, &token).await;
    let app = wrap_auth(router(state), token);

    let res = app.oneshot(download_request(job.id)).await.unwrap();

    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn another_members_job_is_not_visible() {
    let server = MockServer::start().await;
    let state = test_state(&server).await;
    let admin_token = seed_session(&server, &state).await;
    let member_token = seed_member_session(&server, &state).await;
    let job = JobSeed::new(DOWNLOAD_ZIP_KIND)
        .create(&state, &member_token)
        .await;
    let app = wrap_auth(router(state), admin_token);

    let res = app.oneshot(download_request(job.id)).await.unwrap();

    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
