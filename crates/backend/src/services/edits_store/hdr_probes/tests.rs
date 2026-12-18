use chrono::TimeZone;

use super::super::tests::{O, store};
use super::*;

fn at(day: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, day, 12, 0, 0).unwrap()
}

#[tokio::test]
async fn probes_are_kept_once_and_only_hdr_files_are_listed() {
    let s = store().await;
    let [hdr, pq, sdr, fresh] = [(); 4].map(|_| Uuid::new_v4());
    s.record_hdr_probes(
        O,
        &[
            (hdr, Some(SourceHdrKind::GainMap)),
            (pq, Some(SourceHdrKind::Pq)),
            (sdr, None),
        ],
        at(1),
    )
    .await
    .unwrap();
    assert_eq!(s.hdr_sources(O).await.unwrap(), HashSet::from([hdr, pq]));
    assert_eq!(
        s.unprobed(O, &[hdr, sdr, fresh]).await.unwrap(),
        vec![fresh]
    );
    assert!(s.is_hdr_source(O, hdr).await.unwrap());
    assert!(!s.is_hdr_source(O, sdr).await.unwrap());
    let other = Uuid::new_v4();
    assert!(s.hdr_sources(other).await.unwrap().is_empty());
    assert_eq!(s.unprobed(other, &[hdr]).await.unwrap(), vec![hdr]);
    s.record_hdr_probes(O, &[(hdr, None)], at(2)).await.unwrap();
    assert_eq!(s.hdr_sources(O).await.unwrap(), HashSet::from([pq]));
}

#[tokio::test]
async fn the_scan_mark_moves_and_purges_with_the_owner() {
    let s = store().await;
    assert_eq!(s.hdr_scan_mark(O).await.unwrap(), None);
    s.set_hdr_scan_mark(O, at(3)).await.unwrap();
    s.set_hdr_scan_mark(O, at(5)).await.unwrap();
    assert_eq!(s.hdr_scan_mark(O).await.unwrap(), Some(at(5)));
    let source = Uuid::new_v4();
    s.record_hdr_probes(O, &[(source, Some(SourceHdrKind::Hlg))], at(5))
        .await
        .unwrap();
    s.purge_owner(O).await.unwrap();
    assert_eq!(s.hdr_scan_mark(O).await.unwrap(), None);
    assert!(s.hdr_sources(O).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_photo_deleted_in_immich_loses_its_probe() {
    let s = store().await;
    let [gone, kept] = [(); 2].map(|_| Uuid::new_v4());
    s.record_hdr_probes(
        O,
        &[
            (gone, Some(SourceHdrKind::GainMap)),
            (kept, Some(SourceHdrKind::GainMap)),
        ],
        at(1),
    )
    .await
    .unwrap();
    s.delete_source(O, gone).await.unwrap();
    assert_eq!(s.hdr_sources(O).await.unwrap(), HashSet::from([kept]));
}
