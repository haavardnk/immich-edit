#![no_main]

use immich_edit_fuzz::{abort_on_own_panics, render_tiny, tiny_options};
use libfuzzer_sys::fuzz_target;
use raw_pipeline::edit_manifest::EditManifest;

fuzz_target!(init: abort_on_own_panics(), |data: &[u8]| {
    let Ok(manifest) = serde_json::from_slice::<EditManifest>(data) else {
        return;
    };
    let saved = EditManifest::from_edits(&manifest.to_edits());
    let edits = saved.to_edits();
    assert_eq!(EditManifest::from_edits(&edits), saved, "a second save must change nothing");
    let text = serde_json::to_vec(&saved).expect("a manifest serializes");
    let reloaded: EditManifest = serde_json::from_slice(&text).expect("a saved manifest parses");
    assert_eq!(reloaded.to_edits(), edits, "edits must survive a save as JSON text");
    render_tiny(&edits, &tiny_options());
});
