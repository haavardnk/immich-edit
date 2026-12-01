use crate::common::*;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn searches_drop_motion_parts_and_audio_but_keep_archived_and_videos() {
    let [photo, archived, clip, motion, audio] =
        [0xb1, 0xb2, 0xb3, 0xb4, 0xb5].map(Uuid::from_u128);
    for minor in [1, 2] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        let items: Vec<Value> = [
            (photo, "IMAGE", "timeline"),
            (archived, "IMAGE", "archive"),
            (clip, "VIDEO", "timeline"),
            (motion, "VIDEO", "hidden"),
            (audio, "AUDIO", "timeline"),
        ]
        .into_iter()
        .map(|(id, kind, visibility)| json!({ "id": id, "type": kind, "visibility": visibility }))
        .collect();
        Mock::given(method("POST"))
            .and(path("/api/search/metadata"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "assets": { "items": items, "count": 5, "total": 5, "nextPage": null, "nextCursor": null }
            })))
            .mount(&server)
            .await;

        let app = test_app(&server).await;
        let query =
            json!({ "filter": {}, "sort": { "field": "taken", "direction": "asc" }, "size": 50 });
        let resp = app
            .clone()
            .oneshot(json_request("POST", "/api/search/metadata", query))
            .await
            .unwrap();
        let page = body_json(resp).await;
        let found: Vec<&str> = page["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| item["id"].as_str())
            .collect();
        let expected = [photo, archived, clip].map(|id| id.to_string());
        assert_eq!(found, expected, "3.{minor} {page}");
    }
}
