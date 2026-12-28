use kamadak_exif::{Field, Tag, Value};

use super::*;

fn taken(offset_minutes: Option<i64>) -> Corrections {
    Corrections {
        taken: Some(Taken {
            wall: WallTime {
                year: 2026,
                month: 10,
                day: 31,
                hour: 14,
                minute: 5,
                second: 49,
            },
            millis: 45,
            offset_minutes,
        }),
        ..Corrections::default()
    }
}

fn text(fields: &[Field], id: u16) -> Option<String> {
    fields
        .iter()
        .find(|field| field.tag.number() == id)
        .and_then(tags::text)
}

fn latitude(fields: &[Field]) -> Vec<(u32, u32)> {
    fields
        .iter()
        .find_map(|field| match &field.value {
            Value::Rational(v) if field.tag == Tag::GPSLatitude => {
                Some(v.iter().map(|p| (p.num, p.denom)).collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

fn placed(latitude: f64, longitude: f64) -> Vec<Field> {
    Corrections {
        location: Location::Set {
            latitude,
            longitude,
        },
        ..Corrections::default()
    }
    .overrides()
}

#[test]
fn a_capture_time_writes_exif_stamps_sub_seconds_and_offsets() {
    let found = taken(Some(-330));
    let tags = found.overrides();
    for id in [0x9003, 0x9004] {
        assert_eq!(text(&tags, id).as_deref(), Some("2026:10:31 14:05:49"));
    }
    for id in [0x9291, 0x9292] {
        assert_eq!(text(&tags, id).as_deref(), Some("045"));
    }
    for id in [0x9011, 0x9012] {
        assert_eq!(text(&tags, id).as_deref(), Some("-05:30"));
    }
    assert_eq!(
        found.cleared(),
        [0x9003, 0x9004, 0x9011, 0x9012, 0x9291, 0x9292]
    );
    assert!(found.rewrites());
}

#[test]
fn a_capture_time_without_an_offset_clears_the_files_offset() {
    let found = taken(None);
    assert_eq!(text(&found.overrides(), 0x9011), None);
    assert!(found.cleared().contains(&0x9011));
}

#[test]
fn coordinates_split_into_whole_minutes_and_seconds() {
    assert_eq!(
        latitude(&placed(9.1, -70.5)),
        vec![(9, 1), (6, 1), (0, 1000)]
    );
    let south = placed(-33.8568, 1.0);
    assert_eq!(latitude(&south), vec![(33, 1), (51, 1), (24_480, 1000)]);
    assert_eq!(text(&south, 0x0001).as_deref(), Some("S"));
}

#[test]
fn an_impossible_location_writes_nothing() {
    for (lat, lon) in [(91.0, 0.0), (0.0, 181.0), (f64::NAN, 0.0)] {
        assert!(placed(lat, lon).is_empty());
    }
}

#[test]
fn a_removed_location_only_drops_the_files_gps() {
    let removed = Corrections {
        location: Location::Remove,
        ..Corrections::default()
    };
    assert!(removed.removes_location() && !removed.rewrites());
    assert!(removed.cleared().is_empty());
}

#[test]
fn a_description_is_written_cut_on_a_character_boundary_or_cleared() {
    let long = Corrections {
        description: Description::Set("ø".repeat(1500)),
        ..Corrections::default()
    };
    let kept = text(&long.overrides(), 0x010e).unwrap();
    assert!(kept.len() <= MAX_TEXT_BYTES && kept.chars().all(|c| c == 'ø'));
    let cleared = Corrections {
        description: Description::Clear,
        ..Corrections::default()
    };
    assert!(cleared.overrides().is_empty());
    assert_eq!(cleared.cleared(), [DESCRIPTION_TAG]);
}

#[test]
fn a_credit_alone_is_written() {
    let credited = Corrections {
        credit: Credit {
            creator: Some("Hanne".into()),
            copyright: None,
        },
        ..Corrections::default()
    };
    assert!(credited.rewrites());
}

#[test]
fn default_corrections_change_nothing() {
    let none = Corrections::default();
    assert!(none.overrides().is_empty() && none.cleared().is_empty() && !none.rewrites());
}
