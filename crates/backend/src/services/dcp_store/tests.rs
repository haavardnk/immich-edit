use super::camera::strip_make;
use super::*;
use crate::services::edits_store::EditsStore;
use std::collections::BTreeSet;

fn build_dcp(model: Option<&str>) -> Vec<u8> {
    build_named_dcp(model, None)
}

fn build_named_dcp(model: Option<&str>, name: Option<&str>) -> Vec<u8> {
    let mut entries: Vec<(u16, u16, u32, Vec<u8>)> = Vec::new();
    let cm: [f32; 9] = [0.6, -0.1, -0.05, -0.3, 1.2, 0.1, 0.02, -0.2, 0.9];
    let mut srational = Vec::new();
    for v in cm {
        srational.extend_from_slice(&((v * 10_000.0).round() as i32).to_le_bytes());
        srational.extend_from_slice(&10_000i32.to_le_bytes());
    }
    entries.push((50721, 10, 9, srational));
    if let Some(m) = model {
        let mut b = m.as_bytes().to_vec();
        b.push(0);
        let count = b.len() as u32;
        entries.push((50708, 2, count, b));
    }
    if let Some(n) = name {
        let mut b = n.as_bytes().to_vec();
        b.push(0);
        let count = b.len() as u32;
        entries.push((50936, 2, count, b));
    }
    entries.sort_by_key(|e| e.0);
    let n = entries.len();
    let ifd_off = 8usize;
    let data_off = ifd_off + 2 + n * 12 + 4;
    let mut out = Vec::new();
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&(ifd_off as u32).to_le_bytes());
    out.extend_from_slice(&(n as u16).to_le_bytes());
    let mut blob = Vec::new();
    for (tag, typ, count, bytes) in &entries {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&typ.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        if bytes.len() <= 4 {
            let mut field = bytes.clone();
            field.resize(4, 0);
            out.extend_from_slice(&field);
        } else {
            let off = data_off + blob.len();
            out.extend_from_slice(&(off as u32).to_le_bytes());
            blob.extend_from_slice(bytes);
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&blob);
    out
}

async fn store() -> (DcpStore, tempfile::TempDir) {
    let edits = EditsStore::migrated_memory().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = DcpStore::new(edits.pool(), dir.path()).unwrap();
    (store, dir)
}

#[tokio::test]
async fn import_list_load_delete_roundtrip() {
    let (store, _dir) = store().await;
    let bytes = build_dcp(Some("SONY ILCE-7M4"));
    let meta = store
        .import(Some("My Profile"), None, false, &bytes)
        .await
        .unwrap();
    assert_eq!(meta.name, "My Profile");
    assert_eq!(meta.camera_model.as_deref(), Some("SONY ILCE-7M4"));
    assert!(!meta.bundled);

    let listed = store.list().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, meta.id);

    store.load(&meta.id).await.unwrap();

    store.soft_delete(&meta.id).await.unwrap();
    assert!(store.list().await.unwrap().is_empty());
    assert!(matches!(
        store.load(&meta.id).await,
        Err(DcpStoreError::NotFound)
    ));
}

#[tokio::test]
async fn import_rejects_duplicate_hash() {
    let (store, _dir) = store().await;
    let bytes = build_dcp(Some("NIKON Z6"));
    store.import(None, None, false, &bytes).await.unwrap();
    let err = store.import(None, None, false, &bytes).await.unwrap_err();
    assert!(matches!(err, DcpStoreError::Duplicate(_)));
}

#[tokio::test]
async fn match_camera_normalizes_model() {
    let (store, _dir) = store().await;
    let bytes = build_dcp(Some("SONY ILCE-7M4"));
    store.import(None, None, false, &bytes).await.unwrap();
    assert!(store.match_camera("ILCE-7M4").await.unwrap().is_some());
    assert!(store.match_camera("Canon EOS R5").await.unwrap().is_none());
}

#[tokio::test]
async fn match_camera_rejects_partial_suffix() {
    let (store, _dir) = store().await;
    let bytes = build_dcp(Some("7M4"));
    store.import(None, None, false, &bytes).await.unwrap();
    assert!(store.match_camera("ILCE-7M4").await.unwrap().is_none());
}

#[tokio::test]
async fn match_camera_uses_model_alias() {
    let (store, _dir) = store().await;
    let bytes = build_dcp(Some("NIKON Z 6_2"));
    store.import(None, None, false, &bytes).await.unwrap();
    assert!(store.match_camera("NIKON Z 6_2").await.unwrap().is_some());
    assert!(store.match_camera("Z6II").await.unwrap().is_some());
    let bytes = build_dcp(Some("Canon EOS 5DS"));
    store.import(None, None, false, &bytes).await.unwrap();
    assert!(
        store
            .match_camera("Canon EOS 5DS R")
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn match_camera_prefers_imported_profile() {
    let (store, _dir) = store().await;
    let bundled = build_named_dcp(Some("SONY ILCE-7M4"), Some("Bundled"));
    let imported = build_named_dcp(Some("SONY ILCE-7M4"), Some("Imported"));
    store.import(None, None, true, &bundled).await.unwrap();
    let imported_meta = store.import(None, None, false, &imported).await.unwrap();
    let matched = store
        .match_camera_meta("ILCE-7M4")
        .await
        .unwrap()
        .expect("camera match");
    assert_eq!(matched.id, imported_meta.id);
    assert!(!matched.bundled);
}

#[tokio::test]
async fn match_cache_follows_import_and_delete() {
    let (store, _dir) = store().await;
    assert!(store.match_camera_meta("ILCE-7M4").await.unwrap().is_none());
    let bytes = build_dcp(Some("SONY ILCE-7M4"));
    let meta = store.import(None, None, false, &bytes).await.unwrap();
    assert!(store.match_camera_meta("ILCE-7M4").await.unwrap().is_some());
    store.soft_delete(&meta.id).await.unwrap();
    assert!(store.match_camera_meta("ILCE-7M4").await.unwrap().is_none());
}

#[tokio::test]
async fn revision_tracks_active_profiles() {
    let (store, _dir) = store().await;
    let initial = store.revision().await.unwrap();
    let bytes = build_dcp(Some("FUJIFILM X-T5"));
    let meta = store.import(None, None, false, &bytes).await.unwrap();
    let imported = store.revision().await.unwrap();
    if initial == imported {
        panic!("profile import did not change revision");
    }

    store.soft_delete(&meta.id).await.unwrap();
    let deleted = store.revision().await.unwrap();
    if deleted != initial {
        panic!("profile deletion did not restore revision");
    }
}

#[tokio::test]
async fn spectral_profiles_match_decoder_and_exif_names() {
    let (store, _dir) = store().await;
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/dcp");
    store.sync_bundled(&assets).await.unwrap();
    let rows = [
        ("EOS-1D X Mark II", "Canon EOS-1D X Mark II"),
        ("EOS-1Ds Mark III", "Canon EOS-1Ds Mark III"),
        ("EOS 200D", "Canon EOS 200D"),
        ("EOS Rebel SL2", "Canon EOS 200D"),
        ("Canon EOS REBEL SL2", "Canon EOS 200D"),
        ("EOS Kiss X9", "Canon EOS 200D"),
        ("EOS 5DS", "Canon EOS 5DS"),
        ("EOS 5DS R", "Canon EOS 5DS"),
        ("EOS M", "Canon EOS M"),
        ("EOS R10", "Canon EOS R10"),
        ("EOS R5 Mark II", "Canon EOS R5m2"),
        ("Canon EOS R5m2", "Canon EOS R5m2"),
        ("EOS R6 Mark II", "Canon EOS R6m2"),
        ("Canon EOS R6m2", "Canon EOS R6m2"),
        ("PowerShot S90", "Canon PowerShot S90"),
        ("GFX 100", "FUJIFILM GFX 100"),
        ("L1D-20c", "Hasselblad L1D-20c"),
        ("L2D-20c", "Hasselblad L2D-20c"),
        ("D70", "NIKON D70"),
        ("DSC-RX100M4", "SONY DSC-RX100M4"),
        ("ILCE-7CM2", "SONY ILCE-7CM2"),
        ("ILCE-7RM2", "SONY ILCE-7RM2"),
        ("ILCE-7SM2", "SONY ILCE-7SM2"),
    ];
    let mut wrong = Vec::new();
    for (name, expected) in rows {
        let matched = store.match_camera_meta(name).await.unwrap();
        let model = matched.and_then(|meta| meta.camera_model);
        if model.as_deref() != Some(expected) {
            wrong.push(format!("{name} matched {model:?}, not {expected}"));
        }
    }
    assert!(wrong.is_empty(), "decoder names: {wrong:#?}");
}

#[tokio::test]
async fn every_bundled_profile_imports_and_owns_its_auto_match() {
    let (store, _dir) = store().await;
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/dcp");
    store.sync_bundled(&assets).await.unwrap();
    let contents: BTreeSet<String> = std::fs::read_dir(&assets)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("dcp"))
        .map(|path| blob_store::content_hash(&std::fs::read(path).unwrap()))
        .collect();
    assert!(!contents.is_empty());
    let profiles = store.list().await.unwrap();
    assert_eq!(profiles.len(), contents.len());
    let mut wrong = Vec::new();
    for profile in profiles {
        let Some(model) = profile.camera_model else {
            wrong.push(format!("{} (no camera model)", profile.name));
            continue;
        };
        let normalized = normalize_model(&model);
        let core = strip_make(&normalized).to_string();
        for lookup in [model.clone(), core] {
            let matched = store.match_camera_meta(&lookup).await.unwrap();
            if matched.as_ref().map(|meta| &meta.id) != Some(&profile.id) {
                wrong.push(format!(
                    "{lookup} matched {:?}, not {}",
                    matched.map(|meta| meta.name),
                    profile.name
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "bundled auto matches: {wrong:#?}");
}

fn write_bundle(dir: &Path, files: &[(&str, &[u8])]) {
    for entry in std::fs::read_dir(dir).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
}

fn by_name<'a>(profiles: &'a [DcpMeta], name: &str) -> &'a DcpMeta {
    profiles
        .iter()
        .find(|profile| profile.name == name)
        .unwrap()
}

#[tokio::test]
async fn sync_retires_profiles_that_left_the_bundle() {
    let (store, _dir) = store().await;
    let bundle = tempfile::tempdir().unwrap();
    let sony = build_named_dcp(Some("SONY ILCE-7M4"), Some("Sony v1"));
    let nikon = build_named_dcp(Some("NIKON Z 6"), Some("Nikon"));
    write_bundle(bundle.path(), &[("sony.dcp", &sony), ("nikon.dcp", &nikon)]);
    let first = store.sync_bundled(bundle.path()).await.unwrap();
    assert_eq!(
        first,
        BundleSync {
            imported: 2,
            retired: 0,
            restored: 0
        }
    );
    let before = store.revision().await.unwrap();

    let sony_v2 = build_named_dcp(Some("SONY ILCE-7M4"), Some("Sony v2"));
    write_bundle(bundle.path(), &[("sony.dcp", &sony_v2)]);
    let second = store.sync_bundled(bundle.path()).await.unwrap();
    assert_eq!(
        second,
        BundleSync {
            imported: 1,
            retired: 2,
            restored: 0
        }
    );
    assert_ne!(store.revision().await.unwrap(), before);

    let profiles = store.list().await.unwrap();
    let old = by_name(&profiles, "Sony v1");
    let new = by_name(&profiles, "Sony v2");
    let removed = by_name(&profiles, "Nikon");
    assert!(old.retired && removed.retired && !new.retired);
    assert_eq!(old.replacement.as_deref(), Some(new.id.as_str()));
    assert_eq!(removed.replacement, None);
    assert_eq!(new.replacement, None);

    let matched = store.match_camera_meta("ILCE-7M4").await.unwrap().unwrap();
    assert_eq!(matched.id, new.id);
    assert!(
        store
            .match_camera_meta("NIKON Z 6")
            .await
            .unwrap()
            .is_none()
    );
    store.load(&old.id).await.unwrap();
    assert!(store.meta(&old.id).await.unwrap().unwrap().retired);
}

#[tokio::test]
async fn sync_restores_a_profile_that_returns() {
    let (store, _dir) = store().await;
    let bundle = tempfile::tempdir().unwrap();
    let nikon = build_named_dcp(Some("NIKON Z 6"), Some("Nikon"));
    let sony = build_named_dcp(Some("SONY ILCE-7M4"), Some("Sony"));
    write_bundle(bundle.path(), &[("nikon.dcp", &nikon)]);
    store.sync_bundled(bundle.path()).await.unwrap();
    write_bundle(bundle.path(), &[("sony.dcp", &sony)]);
    store.sync_bundled(bundle.path()).await.unwrap();
    assert!(
        store
            .match_camera_meta("NIKON Z 6")
            .await
            .unwrap()
            .is_none()
    );

    write_bundle(
        bundle.path(),
        &[("sony.dcp", &sony), ("renamed.dcp", &nikon)],
    );
    let sync = store.sync_bundled(bundle.path()).await.unwrap();
    assert_eq!(
        sync,
        BundleSync {
            imported: 0,
            retired: 0,
            restored: 1
        }
    );
    let profiles = store.list().await.unwrap();
    assert_eq!(profiles.len(), 2);
    assert!(profiles.iter().all(|profile| !profile.retired));
    assert!(
        store
            .match_camera_meta("NIKON Z 6")
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn sync_leaves_profiles_without_a_shipped_bundle() {
    let (store, _dir) = store().await;
    let bundle = tempfile::tempdir().unwrap();
    let nikon = build_named_dcp(Some("NIKON Z 6"), Some("Nikon"));
    write_bundle(bundle.path(), &[("nikon.dcp", &nikon)]);
    store.sync_bundled(bundle.path()).await.unwrap();
    let missing = bundle.path().join("missing");
    assert_eq!(
        store.sync_bundled(&missing).await.unwrap(),
        BundleSync::default()
    );
    write_bundle(bundle.path(), &[("broken.dcp", b"not a profile")]);
    assert_eq!(
        store.sync_bundled(bundle.path()).await.unwrap(),
        BundleSync::default()
    );
    assert!(!store.list().await.unwrap()[0].retired);
}

#[tokio::test]
async fn importing_a_retired_profile_adopts_it() {
    let (store, _dir) = store().await;
    let bundle = tempfile::tempdir().unwrap();
    let old = build_named_dcp(Some("NIKON Z 6"), Some("Nikon v1"));
    let new = build_named_dcp(Some("NIKON Z 6"), Some("Nikon v2"));
    write_bundle(bundle.path(), &[("nikon.dcp", &old)]);
    store.sync_bundled(bundle.path()).await.unwrap();
    let retired = store.list().await.unwrap().remove(0);
    write_bundle(bundle.path(), &[("nikon.dcp", &new)]);
    store.sync_bundled(bundle.path()).await.unwrap();

    let adopted = store.import(None, None, false, &old).await.unwrap();
    assert_eq!(adopted.id, retired.id);
    assert!(!adopted.bundled && !adopted.retired);
    let matched = store.match_camera_meta("NIKON Z 6").await.unwrap().unwrap();
    assert_eq!(matched.id, retired.id);
    let sync = store.sync_bundled(bundle.path()).await.unwrap();
    assert_eq!(sync, BundleSync::default());
}

#[tokio::test]
async fn sync_never_retires_imported_profiles() {
    let (store, _dir) = store().await;
    let bundle = tempfile::tempdir().unwrap();
    let imported = build_named_dcp(Some("NIKON Z 6"), Some("Mine"));
    store.import(None, None, false, &imported).await.unwrap();
    let sync = store.sync_bundled(bundle.path()).await.unwrap();
    assert_eq!(sync, BundleSync::default());
    assert!(!store.list().await.unwrap()[0].retired);
}

#[tokio::test]
async fn a_profile_fits_its_own_camera_even_when_retired() {
    let (store, _dir) = store().await;
    let bundle = tempfile::tempdir().unwrap();
    let sony = build_named_dcp(Some("SONY ILCE-7M4"), Some("Sony"));
    let nikon = build_named_dcp(Some("NIKON Z 6"), Some("Nikon"));
    let anywhere = build_named_dcp(None, Some("Anywhere"));
    write_bundle(bundle.path(), &[("sony.dcp", &sony), ("nikon.dcp", &nikon)]);
    store.sync_bundled(bundle.path()).await.unwrap();
    write_bundle(bundle.path(), &[("nikon.dcp", &nikon)]);
    store.sync_bundled(bundle.path()).await.unwrap();
    let anywhere = store.import(None, None, false, &anywhere).await.unwrap();
    let profiles = store.list().await.unwrap();
    let sony = by_name(&profiles, "Sony");
    let nikon = by_name(&profiles, "Nikon");
    assert!(sony.retired);

    assert_eq!(
        store.fitting_exif(Some("SONY"), "ILCE-7M4").await.unwrap(),
        vec![sony.id.clone()]
    );
    assert_eq!(
        store
            .fitting_exif(Some("NIKON CORPORATION"), "Z 6")
            .await
            .unwrap(),
        vec![nikon.id.clone()]
    );
    assert!(store.fitting_exif(None, "").await.unwrap().is_empty());

    assert!(
        store
            .fits_exif(&sony.id, None, Some("ILCE-7M4"))
            .await
            .unwrap()
    );
    assert!(!store.fits_exif(&sony.id, None, Some("Z 6")).await.unwrap());
    assert!(!store.fits_exif(&sony.id, None, None).await.unwrap());
    assert!(store.fits_exif(&anywhere.id, None, None).await.unwrap());
    assert!(
        !store
            .fits_exif("missing", None, Some("ILCE-7M4"))
            .await
            .unwrap()
    );
}
