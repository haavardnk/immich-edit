use raw_pipeline::hdr::SourceHdrKind;

use super::*;

const GAIN_MAP: SourceHdrInfo = SourceHdrInfo {
    kind: SourceHdrKind::GainMap,
    headroom_stops: 2.5,
};

fn json(hdr: Option<FrameHdr>) -> serde_json::Value {
    serde_json::to_value(hdr).unwrap()
}

#[test]
fn an_sdr_photo_without_hdr_sends_no_header() {
    if let Some(hdr) = frame_hdr(&HdrEdits::default(), None, false) {
        panic!("an sdr frame named hdr: {hdr:?}");
    }
}

#[test]
fn an_hdr_file_names_its_source_and_whether_the_frame_carries_the_gain() {
    let shown = json(frame_hdr(&HdrEdits::default(), Some(GAIN_MAP), true));
    let expected = serde_json::json!({
        "source": { "kind": "gain_map", "headroom_stops": 2.5 },
        "enabled": true,
        "headroom_stops": 2.5,
        "frame": true
    });
    if shown != expected {
        panic!("hdr file header: {shown}");
    }
    let sdr = json(frame_hdr(&HdrEdits::default(), Some(GAIN_MAP), false));
    if sdr["frame"] != false || sdr["source"]["kind"] != "gain_map" {
        panic!("an sdr frame of an hdr file: {sdr}");
    }
}

#[test]
fn hdr_turned_on_or_off_in_the_edit_follows_the_edit() {
    let on = HdrEdits {
        enabled: Some(true),
        headroom_stops: Some(3.0),
    };
    let raw = json(frame_hdr(&on, None, true));
    if raw["source"] != serde_json::Value::Null
        || raw["enabled"] != true
        || raw["headroom_stops"] != 3.0
    {
        panic!("hdr on for an sdr file: {raw}");
    }
    let off = HdrEdits {
        enabled: Some(false),
        headroom_stops: None,
    };
    let file = json(frame_hdr(&off, Some(GAIN_MAP), false));
    if file["enabled"] != false || file["source"]["kind"] != "gain_map" {
        panic!("hdr off for an hdr file: {file}");
    }
}
