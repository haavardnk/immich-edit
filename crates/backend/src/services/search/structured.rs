use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::services::search::filter::{BrowseFilter, ExifMatch, RatingMatch, TextField};
use crate::services::search::flat::timestamp;
use crate::services::search::ids::Ids;
use crate::services::search::query::{PageQuery, SmartQuery, SortField};

pub fn filter(filter: &BrowseFilter, ids: &Ids) -> Map<String, Value> {
    let mut body = Map::new();
    body.insert("trashedAt".into(), json!({ "eq": null }));
    for (field, set) in ids.fields() {
        let matched: Map<String, Value> =
            [("all", &set.all), ("any", &set.any), ("none", &set.none)]
                .into_iter()
                .filter(|(_, ids)| !ids.is_empty())
                .map(|(key, ids)| (key.into(), json!(ids)))
                .collect();
        if !matched.is_empty() {
            body.insert(field.into(), Value::Object(matched));
        }
    }
    if filter.not_in_album {
        body.insert("hasAlbums".into(), json!({ "eq": false }));
    }
    if filter.untagged {
        body.insert("hasTags".into(), json!({ "eq": false }));
    }
    if filter.no_people {
        body.insert("hasPeople".into(), json!({ "eq": false }));
    }
    if filter.favorite {
        body.insert("isFavorite".into(), json!({ "eq": true }));
    }
    if let Some(visibility) = filter.visibility {
        body.insert("visibility".into(), json!({ "eq": visibility }));
    }
    if let Some(media) = filter.media {
        body.insert("type".into(), json!({ "eq": media.immich_type() }));
    }
    match filter.rating {
        Some(RatingMatch::Eq(stars)) => body.insert("rating".into(), json!({ "eq": stars })),
        Some(RatingMatch::Gte(stars)) => body.insert("rating".into(), json!({ "gte": stars })),
        Some(RatingMatch::Lte(stars)) => body.insert(
            "or".into(),
            json!([{ "rating": { "lte": stars } }, { "rating": { "eq": null } }]),
        ),
        Some(RatingMatch::Unrated) => body.insert("rating".into(), json!({ "eq": null })),
        None => None,
    };
    for (field, text) in filter.text_matches() {
        let matched = match field {
            TextField::Ocr => json!({ "matches": text }),
            TextField::FileName | TextField::Description | TextField::Path => {
                json!({ "like": field.immich_text(text) })
            }
        };
        body.insert(field.immich_field().into(), matched);
    }
    for (field, text) in filter.text_exclusions() {
        let matched = body
            .entry(field.immich_field())
            .or_insert_with(|| json!({}));
        matched["notLike"] = field.immich_text(text).into();
    }
    range(
        &mut body,
        "takenAt",
        [
            ("gte", filter.taken_after.map(timestamp)),
            ("lte", filter.taken_before.map(timestamp)),
            ("lt", filter.taken_until.map(timestamp)),
        ],
    );
    range(
        &mut body,
        "fileSizeInBytes",
        [
            ("gte", filter.min_size.map(Value::from)),
            ("lte", filter.max_size.map(Value::from)),
        ],
    );
    for (field, values) in filter.exif_values() {
        match values {
            ExifMatch::Any => {}
            ExifMatch::Unknown => {
                body.insert(field.into(), json!({ "eq": null }));
            }
            ExifMatch::In(values) => {
                body.insert(field.into(), json!({ "in": values }));
            }
        }
    }
    let (added_after, added_before) = filter.added_bounds();
    range(
        &mut body,
        "createdAt",
        [
            ("gte", added_after.map(timestamp)),
            ("lte", added_before.map(timestamp)),
        ],
    );
    range(
        &mut body,
        "updatedAt",
        [("gte", filter.updated_after.map(timestamp))],
    );
    body
}

fn range<const N: usize>(
    body: &mut Map<String, Value>,
    field: &str,
    bounds: [(&str, Option<Value>); N],
) {
    let bounds: Map<String, Value> = bounds
        .into_iter()
        .filter_map(|(key, bound)| Some((key.into(), bound?)))
        .collect();
    if !bounds.is_empty() {
        body.insert(field.into(), Value::Object(bounds));
    }
}

pub fn page(query: &PageQuery, ids: &Ids, cursor: Option<&str>) -> Value {
    let field = match query.sort.field {
        SortField::Rating => "rating",
        SortField::Size => "fileSizeInBytes",
        SortField::Taken => "localDateTime",
        SortField::Added => "fileCreatedAt",
    };
    let body = json!({
        "filter": filter(&query.filter, ids),
        "orderBy": { "field": field, "direction": query.sort.direction },
        "size": query.size,
    });
    paged(body, cursor, query.with_exif)
}

pub fn smart(query: &SmartQuery, ids: &Ids, cursor: Option<&str>) -> Value {
    let mut body = json!({
        "filter": filter(&query.filter, ids),
        "query": query.text,
        "size": query.size,
    });
    if let Some(language) = &query.language {
        body["language"] = language.as_str().into();
    }
    paged(body, cursor, query.with_exif)
}

fn paged(mut body: Value, cursor: Option<&str>, with_exif: bool) -> Value {
    if let Some(token) = cursor {
        body["cursor"] = token.into();
    }
    if with_exif {
        body["withExif"] = true.into();
    }
    body
}

pub fn find(filter_by: &BrowseFilter, ids: &Ids, id: Uuid) -> Value {
    let mut conditions = filter(filter_by, ids);
    conditions.insert("id".into(), json!({ "eq": id }));
    json!({ "filter": conditions, "size": 1, "withExif": true })
}

pub fn count(filter_by: &BrowseFilter, ids: &Ids) -> Value {
    json!({ "filter": filter(filter_by, ids) })
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use super::*;
    use crate::services::search::filter::{MediaKind, Visibility};
    use crate::services::search::ids::IdSet;
    use crate::services::search::query::{Direction, Sort, SortField};

    #[test]
    fn a_browse_page_maps_to_a_structured_immich_filter() {
        let album = Uuid::new_v4();
        let people = IdSet {
            any: vec![Uuid::new_v4(), Uuid::new_v4()],
            ..IdSet::default()
        };
        let tags = IdSet {
            all: vec![Uuid::new_v4()],
            none: vec![Uuid::new_v4()],
            ..IdSet::default()
        };
        let ids = Ids {
            albums: IdSet {
                all: vec![album],
                ..IdSet::default()
            },
            people: people.clone(),
            tags: tags.clone(),
        };
        let query = PageQuery {
            filter: BrowseFilter {
                favorite: true,
                not_in_album: true,
                untagged: true,
                no_people: true,
                visibility: Some(Visibility::Timeline),
                media: Some(MediaKind::Photos),
                rating: Some(RatingMatch::Eq(3)),
                filename: Some(" DSC ".into()),
                filename_excludes: Some(" _edit ".into()),
                path: Some("/photos/".into()),
                path_excludes: Some("/exports/".into()),
                taken_before: Some(Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap()),
                make: ExifMatch::In(vec!["SONY".into(), "FUJIFILM".into()]),
                lens_model: ExifMatch::Unknown,
                state: ExifMatch::In(vec!["Vestland".into(), "Oslo".into()]),
                min_size: Some(1_000_000),
                added_after: Some(Utc.with_ymd_and_hms(2025, 6, 1, 0, 0, 0).unwrap()),
                ..BrowseFilter::default()
            },
            sort: Sort {
                field: SortField::Taken,
                direction: Direction::Asc,
            },
            size: 500,
            cursor: None,
            with_exif: true,
        };
        let expected = json!({
            "filter": {
                "trashedAt": { "eq": null },
                "albumIds": { "all": [album] },
                "personIds": { "any": people.any },
                "hasAlbums": { "eq": false },
                "hasTags": { "eq": false },
                "hasPeople": { "eq": false },
                "tagIds": { "all": tags.all, "none": tags.none },
                "isFavorite": { "eq": true },
                "visibility": { "eq": "timeline" },
                "type": { "eq": "IMAGE" },
                "rating": { "eq": 3 },
                "originalFileName": { "like": "DSC", "notLike": "\\_edit" },
                "originalPath": { "like": "/photos/", "notLike": "/exports/" },
                "takenAt": { "lte": "2024-01-01T00:00:00.000Z" },
                "make": { "in": ["SONY", "FUJIFILM"] },
                "lensModel": { "eq": null },
                "state": { "in": ["Vestland", "Oslo"] },
                "fileSizeInBytes": { "gte": 1_000_000 },
                "createdAt": { "gte": "2025-06-01T00:00:00.000Z" },
            },
            "orderBy": { "field": "localDateTime", "direction": "asc" },
            "size": 500,
            "cursor": "next",
            "withExif": true,
        });
        let body = page(&query, &ids, Some("next"));
        if body != expected {
            panic!("structured body was {body}");
        }
    }

    #[test]
    fn text_fields_match_substrings_and_ocr_by_similarity() {
        let filter_by = BrowseFilter {
            description: Some(" 100% fjord ".into()),
            path: Some("/2024_06/".into()),
            ocr: Some("exit_5".into()),
            filename: Some("  ".into()),
            ..BrowseFilter::default()
        };
        let expected = json!({
            "filter": {
                "trashedAt": { "eq": null },
                "description": { "like": "100\\% fjord" },
                "originalPath": { "like": "/2024\\_06/" },
                "ocr": { "matches": "exit_5" },
            }
        });
        let body = count(&filter_by, &Ids::default());
        if body != expected {
            panic!("text body was {body}");
        }
    }

    #[test]
    fn an_exclusion_alone_is_a_not_like_and_a_blank_one_is_dropped() {
        let cases = [
            (
                Some("_edit"),
                None,
                json!({ "notLike": "\\_edit" }),
                Value::Null,
            ),
            (
                None,
                Some(" /2024_exports/ "),
                Value::Null,
                json!({ "notLike": "/2024\\_exports/" }),
            ),
            (Some("  "), Some(""), Value::Null, Value::Null),
        ];
        for (name, path, name_sent, path_sent) in cases {
            let filter_by = BrowseFilter {
                filename_excludes: name.map(Into::into),
                path_excludes: path.map(Into::into),
                ..BrowseFilter::default()
            };
            let body = count(&filter_by, &Ids::default());
            if body["filter"]["originalFileName"] != name_sent
                || body["filter"]["originalPath"] != path_sent
            {
                panic!("{name:?} and {path:?} sent {body}");
            }
        }
    }

    #[test]
    fn a_smart_body_names_the_query_language_only_when_given() {
        for language in [Some("zh-TW"), None] {
            let query = SmartQuery {
                text: "dog".into(),
                filter: BrowseFilter::default(),
                size: 10,
                cursor: None,
                with_exif: false,
                language: language.map(Into::into),
            };
            let body = smart(&query, &Ids::default(), None);
            if body.get("language").and_then(Value::as_str) != language
                || body.get("language").is_some_and(Value::is_null)
            {
                panic!("smart body was {body}");
            }
        }
    }

    #[test]
    fn smart_search_carries_text_matches_and_an_at_most_rating() {
        let query = SmartQuery {
            text: "boats".into(),
            filter: BrowseFilter {
                filename: Some("DSC".into()),
                rating: Some(RatingMatch::Lte(2)),
                ..BrowseFilter::default()
            },
            size: 50,
            cursor: None,
            with_exif: false,
            language: Some("nb-NO".into()),
        };
        let expected = json!({
            "query": "boats",
            "size": 50,
            "cursor": "next",
            "language": "nb-NO",
            "filter": {
                "trashedAt": { "eq": null },
                "originalFileName": { "like": "DSC" },
                "or": [{ "rating": { "lte": 2 } }, { "rating": { "eq": null } }],
            }
        });
        let body = smart(&query, &Ids::default(), Some("next"));
        if body != expected {
            panic!("smart body was {body}");
        }
    }

    #[test]
    fn an_exclusive_taken_end_is_sent_as_lt_beside_the_picked_bounds() {
        let filter_by = BrowseFilter {
            taken_after: Some(Utc.with_ymd_and_hms(2024, 3, 1, 0, 0, 0).unwrap()),
            taken_before: Some(Utc.with_ymd_and_hms(2024, 3, 15, 22, 59, 59).unwrap()),
            taken_until: Some(Utc.with_ymd_and_hms(2024, 4, 1, 0, 0, 0).unwrap()),
            ..BrowseFilter::default()
        };
        let expected = json!({
            "filter": {
                "trashedAt": { "eq": null },
                "takenAt": {
                    "gte": "2024-03-01T00:00:00.000Z",
                    "lte": "2024-03-15T22:59:59.000Z",
                    "lt": "2024-04-01T00:00:00.000Z",
                },
            }
        });
        let body = count(&filter_by, &Ids::default());
        if body != expected {
            panic!("month structured body was {body}");
        }
    }

    #[test]
    fn a_rating_sort_orders_by_rating() {
        let query = PageQuery {
            filter: BrowseFilter::default(),
            sort: Sort {
                field: SortField::Rating,
                direction: Direction::Desc,
            },
            size: 10,
            cursor: None,
            with_exif: false,
        };
        let body = page(&query, &Ids::default(), None);
        if body["orderBy"] != json!({ "field": "rating", "direction": "desc" }) {
            panic!("rating sort body was {body}");
        }
    }

    #[test]
    fn a_window_probe_matches_one_asset_by_id() {
        let id = Uuid::new_v4();
        let filter_by = BrowseFilter {
            rating: Some(RatingMatch::Unrated),
            ..BrowseFilter::default()
        };
        let expected = json!({
            "filter": {
                "trashedAt": { "eq": null },
                "rating": { "eq": null },
                "id": { "eq": id },
            },
            "size": 1,
            "withExif": true,
        });
        let body = find(&filter_by, &Ids::default(), id);
        if body != expected {
            panic!("find body was {body}");
        }
    }
}
