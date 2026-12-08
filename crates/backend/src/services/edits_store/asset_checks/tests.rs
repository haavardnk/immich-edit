use chrono::TimeZone;

use super::super::tests::{O, manifest_with_exposure, store, write};
use super::*;

fn at(day: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, 12, 0, 0).unwrap()
}

fn present(owned: bool, checksum: Option<&str>) -> AssetCheck {
    AssetCheck::Present {
        owned,
        checksum: checksum.map(str::to_string),
    }
}

async fn edit(s: &EditsStore, owner: Uuid, source: Uuid) {
    s.put(
        owner,
        AssetKey::master(source),
        write(manifest_with_exposure(1.0)),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn edited_sources_cover_edits_and_copies_once() {
    let s = store().await;
    let edited = Uuid::new_v4();
    let copied = Uuid::new_v4();
    edit(&s, O, edited).await;
    let copy = s.create_copy(O, edited, None).await.unwrap();
    s.put(O, copy.id, write(manifest_with_exposure(0.5)))
        .await
        .unwrap();
    s.create_copy(O, copied, None).await.unwrap();

    let mut expected = vec![edited, copied];
    expected.sort();
    assert_eq!(s.edited_sources(O).await.unwrap(), expected);
    assert_eq!(s.edited_owners().await.unwrap(), vec![O]);
    assert!(s.edited_sources(Uuid::new_v4()).await.unwrap().is_empty());
}

#[tokio::test]
async fn only_an_owned_photo_is_marked_and_a_return_clears_it() {
    let s = store().await;
    let [owned, shared, unseen] = [(); 3].map(|_| Uuid::new_v4());
    let seen = [
        (owned, present(true, Some("sum"))),
        (shared, present(false, Some("other"))),
    ];
    assert_eq!(s.record_checks(O, &seen, at(1)).await.unwrap(), 0);
    let gone = [
        (owned, AssetCheck::Missing),
        (shared, AssetCheck::Missing),
        (unseen, AssetCheck::Missing),
    ];
    assert_eq!(s.record_checks(O, &gone, at(2)).await.unwrap(), 1);
    s.record_checks(O, &gone, at(3)).await.unwrap();
    assert_eq!(s.expired_orphans(O, at(2)).await.unwrap(), vec![owned]);
    assert!(s.expired_orphans(O, at(1)).await.unwrap().is_empty());
    assert_eq!(
        s.owned_checksums(O).await.unwrap(),
        HashMap::from([(owned, "sum".to_string())])
    );

    s.record_checks(O, &[(owned, present(false, None))], at(4))
        .await
        .unwrap();
    assert!(s.expired_orphans(O, at(4)).await.unwrap().is_empty());
    assert_eq!(
        s.owned_checksums(O).await.unwrap(),
        HashMap::from([(owned, "sum".to_string())])
    );
}

#[tokio::test]
async fn pruning_drops_checks_of_sources_no_longer_edited() {
    let s = store().await;
    let other = Uuid::new_v4();
    let [kept, dropped] = [(); 2].map(|_| Uuid::new_v4());
    edit(&s, O, kept).await;
    let checks = [
        (kept, present(true, Some("a"))),
        (dropped, present(true, Some("b"))),
    ];
    s.record_checks(O, &checks, at(1)).await.unwrap();
    s.record_checks(other, &checks, at(1)).await.unwrap();

    assert_eq!(s.prune_asset_checks().await.unwrap(), 3);
    assert_eq!(
        s.owned_checksums(O).await.unwrap(),
        HashMap::from([(kept, "a".to_string())])
    );
}

#[tokio::test]
async fn delete_source_removes_the_master_and_every_copy() {
    let s = store().await;
    let source = Uuid::new_v4();
    let kept = Uuid::new_v4();
    let master = AssetKey::master(source);
    edit(&s, O, source).await;
    let copy = s.create_copy(O, source, Some("Warm")).await.unwrap();
    s.put(O, copy.id, write(manifest_with_exposure(0.5)))
        .await
        .unwrap();
    edit(&s, O, kept).await;
    s.record_checks(O, &[(source, present(true, Some("a")))], at(1))
        .await
        .unwrap();

    let keys = s.delete_source(O, source).await.unwrap();
    assert_eq!(keys, vec![master, copy.id]);
    assert!(s.get(O, master).await.unwrap().is_none());
    assert!(s.get(O, copy.id).await.unwrap().is_none());
    assert!(s.list_copies(O, source).await.unwrap().is_empty());
    assert!(s.owned_checksums(O).await.unwrap().is_empty());
    assert_eq!(s.edited_sources(O).await.unwrap(), vec![kept]);
}

#[tokio::test]
async fn purge_owner_drops_asset_checks() {
    let s = store().await;
    let source = Uuid::new_v4();
    let other = Uuid::new_v4();
    edit(&s, O, source).await;
    edit(&s, other, source).await;
    s.record_checks(O, &[(source, present(true, Some("a")))], at(1))
        .await
        .unwrap();
    s.record_checks(other, &[(source, present(true, Some("b")))], at(1))
        .await
        .unwrap();

    s.purge_owner(O).await.unwrap();
    assert!(s.owned_checksums(O).await.unwrap().is_empty());
    assert_eq!(
        s.owned_checksums(other).await.unwrap(),
        HashMap::from([(source, "b".to_string())])
    );
}
