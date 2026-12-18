use crate::common::*;
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use wiremock::matchers::{body_partial_json, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn search_response(
    ids: &[Uuid],
    next_page: Option<&str>,
    next_cursor: Option<&str>,
) -> ResponseTemplate {
    let items: Vec<Value> = ids
        .iter()
        .map(|id| json!({ "id": id, "type": "IMAGE" }))
        .collect();
    ResponseTemplate::new(200).set_body_json(json!({
        "assets": {
            "items": items, "count": ids.len(), "total": ids.len(),
            "nextPage": next_page, "nextCursor": next_cursor
        }
    }))
}

async fn mount_search(
    server: &MockServer,
    route: &str,
    body: Value,
    response: ResponseTemplate,
    priority: u8,
) {
    Mock::given(method("POST"))
        .and(path(route))
        .and(body_partial_json(body))
        .respond_with(response)
        .with_priority(priority)
        .mount(server)
        .await;
}

async fn mount_library(server: &MockServer, tags: Value) {
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(tags))
        .mount(server)
        .await;
}

async fn post(app: &axum::Router, uri: &str, body: Value) -> Value {
    let resp = app
        .clone()
        .oneshot(json_request("POST", uri, body.clone()))
        .await
        .unwrap();
    if resp.status() != StatusCode::OK {
        panic!("{uri} {body} gave {}", resp.status());
    }
    body_json(resp).await
}

fn ids(page: &Value) -> Vec<String> {
    page["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn metadata_pages_follow_the_returned_cursor() {
    let flat_first = json!({ "page": 1, "albumIds": [album_id()], "order": "asc" });
    let structured_first = json!({
        "filter": { "albumIds": { "all": [album_id()] }, "trashedAt": { "eq": null } },
        "orderBy": { "field": "localDateTime", "direction": "asc" },
    });
    for (minor, first, second, first_page) in [
        (
            1,
            flat_first,
            json!({ "page": 2 }),
            search_response(&[asset_id()], Some("2"), None),
        ),
        (
            2,
            structured_first,
            json!({ "cursor": "immich-next" }),
            search_response(&[asset_id()], None, Some("immich-next")),
        ),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        mount_search(&server, "/api/search/metadata", first, first_page, 5).await;
        let last_page = search_response(&[asset_id()], None, None);
        mount_search(&server, "/api/search/metadata", second, last_page, 2).await;

        let app = test_app(&server).await;
        let query = json!({
            "filter": { "scope": { "album": album_id() } },
            "sort": { "field": "taken", "direction": "asc" },
            "size": 1,
        });
        let first = post(&app, "/api/search/metadata", query.clone()).await;
        let Some(cursor) = first["nextCursor"].as_str() else {
            panic!("3.{minor} first page should carry a cursor: {first}");
        };
        let mut next = query;
        next["cursor"] = cursor.into();
        let second = post(&app, "/api/search/metadata", next).await;
        if !second["nextCursor"].is_null() || ids(&second) != [asset_id().to_string()] {
            panic!("3.{minor} second page {second}");
        }
    }
}

#[tokio::test]
async fn smart_search_pages_in_the_server_shape() {
    let [a, b, c] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    let flat = (
        json!({}),
        json!({ "query": "red car", "page": 1, "size": 2 }),
        json!({ "page": 2 }),
        search_response(&[a, b], Some("2"), None),
    );
    let structured = (
        json!({ "rating": { "gte": 3 }, "minSize": 1000 }),
        json!({
            "query": "red car",
            "size": 2,
            "filter": { "rating": { "gte": 3 }, "fileSizeInBytes": { "gte": 1000 } },
        }),
        json!({ "cursor": "immich-next" }),
        search_response(&[a, b], None, Some("immich-next")),
    );
    for ((major, minor), (filter, first, second, first_page)) in
        [((3, 1), flat.clone()), ((3, 4), flat), ((4, 0), structured)]
    {
        let server = MockServer::start().await;
        mock_server_version(&server, major, minor, 2).await;
        if major == 4 {
            let flat_body = ResponseTemplate::new(500);
            mount_search(
                &server,
                "/api/search/smart",
                json!({ "page": 1 }),
                flat_body,
                1,
            )
            .await;
        }
        mount_search(&server, "/api/search/smart", first, first_page, 5).await;
        let last_page = search_response(&[c], None, None);
        mount_search(&server, "/api/search/smart", second, last_page, 2).await;

        let app = test_app(&server).await;
        let query = json!({ "text": "red car", "filter": filter, "size": 2 });
        let first = post(&app, "/api/search/smart", query.clone()).await;
        let Some(cursor) = first["nextCursor"].as_str() else {
            panic!("{major}.{minor} first page should carry a cursor: {first}");
        };
        if ids(&first) != [a.to_string(), b.to_string()] {
            panic!("{major}.{minor} first page {first}");
        }
        let mut next = query;
        next["cursor"] = cursor.into();
        let second = post(&app, "/api/search/smart", next).await;
        if !second["nextCursor"].is_null() || ids(&second) != [c.to_string()] {
            panic!("{major}.{minor} second page {second}");
        }
    }
}

#[tokio::test]
async fn statistics_count_with_the_server_shape() {
    for (minor, body) in [
        (1, json!({ "tagIds": [tag_id()] })),
        (2, json!({ "filter": { "tagIds": { "all": [tag_id()] } } })),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        let total = ResponseTemplate::new(200).set_body_json(json!({ "total": 7 }));
        mount_search(&server, "/api/search/statistics", body, total, 5).await;

        let app = test_app(&server).await;
        let query = json!({ "filter": { "scope": { "tag": tag_id() } } });
        let stats = post(&app, "/api/search/statistics", query).await;
        if stats["total"] != 7 {
            panic!("3.{minor} statistics {stats}");
        }
    }
}

#[tokio::test]
async fn a_rating_range_needs_structured_search() {
    let ranges = [
        (json!({ "gte": 3 }), json!({ "rating": { "gte": 3 } })),
        (
            json!({ "lte": 2 }),
            json!({ "or": [{ "rating": { "lte": 2 } }, { "rating": { "eq": null } }] }),
        ),
    ];
    let cases = ranges.into_iter().flat_map(|(rating, immich)| {
        [
            (1, StatusCode::BAD_REQUEST, rating.clone(), immich.clone()),
            (2, StatusCode::OK, rating, immich),
        ]
    });
    for (minor, expected, rating, immich) in cases {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        let total = ResponseTemplate::new(200).set_body_json(json!({ "total": 4 }));
        mount_search(
            &server,
            "/api/search/statistics",
            json!({ "filter": immich }),
            total,
            5,
        )
        .await;

        let query = json!({ "filter": { "rating": rating } });
        let resp = test_app(&server)
            .await
            .oneshot(json_request("POST", "/api/search/statistics", query))
            .await
            .unwrap();
        if resp.status() != expected {
            panic!("3.{minor} rating {rating} gave {}", resp.status());
        }
    }
}

#[tokio::test]
async fn managed_tag_filters_follow_the_server_shape() {
    let reject = Uuid::new_v4();
    let red = Uuid::new_v4();
    for (minor, filter, body) in [
        (
            1,
            json!({ "rejected": "only" }),
            Some(json!({ "tagIds": [reject] })),
        ),
        (1, json!({ "rejected": "hide" }), None),
        (
            1,
            json!({ "label": "red" }),
            Some(json!({ "tagIds": [red] })),
        ),
        (1, json!({ "label": "none" }), None),
        (
            2,
            json!({ "rejected": "only", "label": "red" }),
            Some(json!({ "filter": { "tagIds": { "all": [reject, red] } } })),
        ),
        (
            2,
            json!({ "rejected": "hide", "label": "none" }),
            Some(json!({ "filter": { "tagIds": { "none": [reject, red] } } })),
        ),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        mount_library(
            &server,
            json!([
                { "id": reject, "name": "reject", "value": "immich-edit/reject" },
                { "id": red, "name": "red", "value": "immich-edit/label/red" }
            ]),
        )
        .await;
        if let Some(body) = &body {
            let total = ResponseTemplate::new(200).set_body_json(json!({ "total": 3 }));
            mount_search(&server, "/api/search/statistics", body.clone(), total, 5).await;
        }

        let query = json!({ "filter": filter });
        let resp = test_app(&server)
            .await
            .oneshot(json_request("POST", "/api/search/statistics", query))
            .await
            .unwrap();
        let expected = if body.is_some() {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        if resp.status() != expected {
            panic!("3.{minor} {filter} gave {}", resp.status());
        }
    }
}

#[tokio::test]
async fn searches_that_cannot_match_are_empty_without_reaching_immich() {
    for (minor, filter) in [
        (2, json!({ "rejected": "only" })),
        (
            1,
            json!({ "scope": { "album": album_id() }, "notInAlbum": true }),
        ),
        (1, json!({ "scope": { "tag": tag_id() }, "untagged": true })),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        mount_library(&server, json!([])).await;
        let app = test_app(&server).await;

        let page = post(
            &app,
            "/api/search/metadata",
            json!({ "filter": filter, "size": 10 }),
        )
        .await;
        let stats = post(&app, "/api/search/statistics", json!({ "filter": filter })).await;

        if !ids(&page).is_empty() || !page["nextCursor"].is_null() || stats["total"] != 0 {
            panic!("3.{minor} {filter} gave {page} and {stats}");
        }
        let reached = server
            .received_requests()
            .await
            .unwrap_or_default()
            .iter()
            .any(|request| request.url.path().starts_with("/api/search/"));
        if reached {
            panic!("3.{minor} {filter} cannot match but reached Immich");
        }
    }
}

#[tokio::test]
async fn added_sort_walks_the_timeline_and_hydrates_through_search() {
    let [newer, older, partner] = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
    for (minor, hydrate) in [
        (
            1,
            json!({
                "visibility": "timeline",
                "createdAfter": "2024-02-02T00:00:00.000Z",
                "createdBefore": "2024-02-03T10:00:00.124Z",
            }),
        ),
        (
            2,
            json!({ "filter": {
                "visibility": { "eq": "timeline" },
                "createdAt": {
                    "gte": "2024-02-02T00:00:00.000Z",
                    "lte": "2024-02-03T10:00:00.124Z",
                },
            } }),
        ),
    ] {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        Mock::given(method("GET"))
            .and(path("/api/timeline/buckets"))
            .and(query_param("orderBy", "createdAt"))
            .and(query_param("order", "desc"))
            .and(query_param("visibility", "timeline"))
            .and(query_param("withPartners", "true"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!([{ "timeBucket": "2024-02-01", "count": 2 }])),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/timeline/bucket"))
            .and(query_param("timeBucket", "2024-02-01"))
            .and(query_param("orderBy", "createdAt"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": [newer, older],
                "createdAt": ["2024-02-03T10:00:00.123456", "2024-02-01T09:00:00"],
            })))
            .mount(&server)
            .await;
        let found = search_response(&[partner, newer], None, None);
        mount_search(&server, "/api/search/metadata", hydrate, found, 5).await;

        let app = test_app(&server).await;
        let query = json!({
            "filter": { "visibility": "timeline", "addedAfter": "2024-02-02T00:00:00Z" },
            "sort": { "field": "added", "direction": "desc" },
            "size": 10,
        });
        let page = post(&app, "/api/search/metadata", query).await;
        if ids(&page) != [newer.to_string()] || !page["nextCursor"].is_null() {
            panic!("3.{minor} added page {page}");
        }
    }
}

#[tokio::test]
async fn rating_and_size_sorts_need_structured_search() {
    let cases = [("rating", "rating"), ("size", "fileSizeInBytes")]
        .into_iter()
        .flat_map(|(field, immich)| {
            [
                (1, StatusCode::BAD_REQUEST, field, immich),
                (2, StatusCode::OK, field, immich),
            ]
        });
    for (minor, expected, field, immich) in cases {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, minor, 2).await;
        let ordered = json!({ "orderBy": { "field": immich, "direction": "desc" } });
        let found = search_response(&[asset_id()], None, None);
        mount_search(&server, "/api/search/metadata", ordered, found, 5).await;

        let query = json!({
            "filter": {},
            "sort": { "field": field, "direction": "desc" },
            "size": 10,
        });
        let resp = test_app(&server)
            .await
            .oneshot(json_request("POST", "/api/search/metadata", query))
            .await
            .unwrap();
        if resp.status() != expected {
            panic!("3.{minor} {field} sort gave {}", resp.status());
        }
    }
}

#[tokio::test]
async fn malformed_searches_are_rejected_before_immich() {
    let server = MockServer::start().await;
    mock_server_version(&server, 3, 2, 2).await;
    let app = test_app(&server).await;
    let flat_cursor = URL_SAFE_NO_PAD.encode(br#"{"kind":"page","page":2}"#);
    for (route, body) in [
        (
            "/api/search/metadata",
            json!({ "albumIds": [album_id()], "size": 10 }),
        ),
        (
            "/api/search/metadata",
            json!({ "filter": {}, "size": 10, "cursor": "garbage!" }),
        ),
        ("/api/search/metadata", json!({ "filter": {}, "size": 0 })),
        (
            "/api/search/metadata",
            json!({ "filter": {}, "size": 10, "cursor": flat_cursor }),
        ),
        (
            "/api/search/locate",
            json!({ "filter": {}, "month": "2024-13", "offset": 0 }),
        ),
        ("/api/search/locate", json!({ "month": "2024-03" })),
        (
            "/api/search/counts",
            json!({ "edges": ["2024-03-02T00:00:00Z", "2024-03-01T00:00:00Z"] }),
        ),
        ("/api/search/counts", json!({ "edges": ["2024-03-01"] })),
    ] {
        let resp = app
            .clone()
            .oneshot(json_request("POST", route, body.clone()))
            .await
            .unwrap();
        if !resp.status().is_client_error() {
            panic!("{route} {body} gave {}", resp.status());
        }
    }
    let reached = server
        .received_requests()
        .await
        .unwrap_or_default()
        .iter()
        .any(|request| request.url.path().starts_with("/api/search/"));
    if reached {
        panic!("a rejected search must not reach Immich");
    }
}

#[tokio::test]
async fn suggestions_fan_out_over_the_closest_selected_parent() {
    let many_makes: Vec<String> = Vec::from_fn(21, |n| format!("make {n}"));
    let cases = [
        (
            json!({ "field": "lensModel", "make": ["SONY"], "model": ["ILCE-7M3", "X-T5"] }),
            "camera-lens-model",
            vec![
                (
                    Some(("model", "ILCE-7M3")),
                    json!(["FE 85mm F1.8", "FE 35mm F1.8"]),
                ),
                (
                    Some(("model", "X-T5")),
                    json!([null, "XF35mmF1.4 R", "FE 35mm F1.8"]),
                ),
            ],
            json!(["FE 35mm F1.8", "FE 85mm F1.8", "XF35mmF1.4 R", null]),
        ),
        (
            json!({ "field": "model", "make": many_makes }),
            "camera-model",
            vec![(None, json!(["x-t5", "ILCE-7M3"]))],
            json!(["ILCE-7M3", "x-t5"]),
        ),
        (
            json!({ "field": "make", "model": ["X-T5"] }),
            "camera-make",
            vec![(None, json!(["SONY", "FUJIFILM"]))],
            json!(["FUJIFILM", "SONY"]),
        ),
        (
            json!({ "field": "city", "country": ["Norway"], "state": [] }),
            "city",
            vec![(Some(("country", "Norway")), json!(["Oslo", "Bergen"]))],
            json!(["Bergen", "Oslo"]),
        ),
    ];
    for (query, kind, upstream, expected) in cases {
        let server = MockServer::start().await;
        mock_server_version(&server, 3, 0, 0).await;
        for (parent, values) in upstream {
            let mock = Mock::given(method("GET"))
                .and(path("/api/search/suggestions"))
                .and(query_param("type", kind))
                .and(query_param("includeNull", "true"));
            let mock = match parent {
                Some((key, value)) => mock
                    .and(query_param(key, value))
                    .and(query_param_is_missing("make"))
                    .and(query_param_is_missing("state")),
                None => mock
                    .and(query_param_is_missing("make"))
                    .and(query_param_is_missing("model"))
                    .and(query_param_is_missing("country")),
            };
            mock.respond_with(ResponseTemplate::new(200).set_body_json(values))
                .expect(1)
                .mount(&server)
                .await;
        }
        let app = test_app(&server).await;
        let values = post(&app, "/api/search/suggestions", query.clone()).await;
        if values != expected {
            panic!("{query} suggested {values}");
        }
    }
}
