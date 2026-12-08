use crate::common::*;
use immich_edit_backend::app;
use immich_edit_backend::asset_key::AssetKey;
use immich_edit_backend::services::apply_preset::{APPLY_PRESET_KIND, run_apply_preset_item};
use raw_pipeline::edit_manifest::EditManifest;
use raw_pipeline::edits::{DcpMode, Edits, WhiteBalance};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::MockServer;

const DCP_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/dcp");

async fn import_profile(state: &immich_edit_backend::state::AppState, file: &str) -> String {
    let bytes = std::fs::read(format!("{DCP_DIR}/{file}")).unwrap();
    state.dcp.import(None, None, true, &bytes).await.unwrap().id
}

fn look(profile: &str) -> Edits {
    let mut edits = Edits::default();
    edits.basic.exposure_ev = 1.5;
    edits.basic.white_balance = WhiteBalance::Absolute {
        kelvin: 3200.0,
        tint: 10.0,
    };
    edits.color.dcp.mode = DcpMode::Profile;
    edits.color.dcp.profile_id = Some(profile.to_string());
    edits
}

enum ProfileFor {
    SameCamera,
    RetiredSame,
    OtherCamera,
}

async fn retire_all_but_nikon(state: &immich_edit_backend::state::AppState) {
    let bundle = tempfile::tempdir().unwrap();
    std::fs::copy(
        format!("{DCP_DIR}/NIKON D70.dcp"),
        bundle.path().join("NIKON D70.dcp"),
    )
    .unwrap();
    state.dcp.sync_bundled(bundle.path()).await.unwrap();
}

async fn apply(profile_for: ProfileFor, tools: Value) -> (Edits, String) {
    let server = MockServer::start().await;
    mock_asset_detail(&server).await;
    let state = test_state(&server).await;
    let sony = import_profile(&state, "SONY ILCE-7M4.dcp").await;
    let nikon = import_profile(&state, "NIKON D70.dcp").await;
    let token = seed_session(&server, &state).await;
    let app = wrap_auth(app::router(state.clone()), token.clone());
    let profile = match profile_for {
        ProfileFor::SameCamera => sony,
        ProfileFor::RetiredSame => {
            retire_all_but_nikon(&state).await;
            sony
        }
        ProfileFor::OtherCamera => nikon,
    };
    let body = json!({
        "name": "Look",
        "manifest": EditManifest::from_edits(&look(&profile)),
        "tools": tools,
    });
    let created = app
        .clone()
        .oneshot(json_request("POST", "/api/presets", body))
        .await
        .unwrap();
    let preset_id = body_json(created).await["id"].clone();
    let job = JobSeed::new(APPLY_PRESET_KIND)
        .params(json!({ "preset_id": preset_id }))
        .create(&state, &token)
        .await;
    let key = AssetKey::from(asset_id());
    run_apply_preset_item(&state, &job, key).await.unwrap();
    let applied = state
        .edits
        .get_edits_or_default(test_user_id(), key)
        .await
        .unwrap();
    (applied, profile)
}

#[tokio::test]
async fn a_preset_applies_only_the_tools_it_carries() {
    let (applied, _) = apply(ProfileFor::SameCamera, json!({ "tone": true })).await;
    assert_eq!(applied.basic.exposure_ev, 1.5);
    assert_eq!(
        applied.basic.white_balance,
        Edits::default().basic.white_balance
    );
    assert_eq!(applied.color.dcp, Edits::default().color.dcp);
}

#[tokio::test]
async fn a_camera_profile_applies_only_to_its_own_camera() {
    let tools = json!({ "tone": true, "dcp": true, "white_balance": true });
    let (same, profile) = apply(ProfileFor::SameCamera, tools.clone()).await;
    assert_eq!(same.color.dcp.mode, DcpMode::Profile);
    assert_eq!(same.color.dcp.profile_id, Some(profile));

    let (retired, profile) = apply(ProfileFor::RetiredSame, tools.clone()).await;
    assert_eq!(retired.color.dcp.mode, DcpMode::Profile);
    assert_eq!(retired.color.dcp.profile_id, Some(profile));

    let (other, _) = apply(ProfileFor::OtherCamera, tools).await;
    assert_eq!(other.color.dcp, Edits::default().color.dcp);
    assert_eq!(other.basic.exposure_ev, 1.5);
    assert!(matches!(
        other.basic.white_balance,
        WhiteBalance::Absolute { .. }
    ));
}
