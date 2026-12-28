use std::os::unix::fs::symlink;
use std::time::Duration;

use tempfile::TempDir;

use super::*;

type Move = fn(&Path, &Path) -> io::Result<()>;

const MOVES: [Move; 3] = [move_new, link_new, claim_new];

fn staged(bytes: &[u8]) -> (TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let from = dir.path().join("0.part");
    fs::write(&from, bytes).unwrap();
    let to = dir.path().join("a.jpg");
    (dir, from, to)
}

fn sha1(bytes: &[u8]) -> String {
    hex::encode(Sha1::digest(bytes))
}

#[test]
fn every_way_to_move_a_file_leaves_one_whole_file() {
    for (index, move_file) in MOVES.into_iter().enumerate() {
        let (_dir, from, to) = staged(b"photo");
        move_file(&from, &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"photo", "way {index}");
        assert!(!from.exists(), "way {index}");
    }
}

#[test]
fn no_way_to_move_a_file_replaces_another() {
    for (index, move_file) in MOVES.into_iter().enumerate() {
        let (_dir, from, to) = staged(b"photo");
        fs::write(&to, b"other").unwrap();
        let error = move_file(&from, &to).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AlreadyExists, "way {index}");
        assert_eq!(fs::read(&to).unwrap(), b"other", "way {index}");
        assert_eq!(fs::read(&from).unwrap(), b"photo", "way {index}");
    }
}

#[test]
fn a_placed_file_keeps_its_time_and_is_writable_for_the_group() {
    let (_dir, from, to) = staged(b"photo");
    let taken = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    place(&from, &to, Some(taken)).unwrap();
    let placed = fs::metadata(&to).unwrap();
    assert_eq!(placed.modified().unwrap(), taken);
    assert_eq!(placed.mode() & 0o777, FILE_MODE);
}

#[test]
fn a_taken_name_is_told_from_the_same_file() {
    let (dir, from, to) = staged(b"photo");
    let look_for = |target: &Path, ours| look(target, 5, &sha1(b"photo"), ours).unwrap();
    assert_eq!(look_for(&to, false), Spot::Free);
    assert_eq!(look_for(&from, false), Spot::Same);
    fs::write(&to, b"other").unwrap();
    assert_eq!(look_for(&to, true), Spot::Taken);
    assert_eq!(look_for(dir.path(), false), Spot::Taken);
    fs::write(&to, b"").unwrap();
    assert_eq!(look_for(&to, false), Spot::Taken);
    assert_eq!(look_for(&to, true), Spot::Free);
    assert!(!to.exists());
}

#[test]
fn folders_are_made_only_inside_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path().join("library");
    let outside = dir.path().join("outside");
    fs::create_dir(&library).unwrap();
    fs::create_dir(&outside).unwrap();
    symlink(&outside, library.join("away")).unwrap();
    let make = |parts: &[&str]| {
        let parts: Vec<String> = parts.iter().map(|part| part.to_string()).collect();
        make_folder(&library, &parts)
    };
    let made = make(&["2026", "03"]).unwrap();
    assert_eq!(made, library.canonicalize().unwrap().join("2026/03"));
    assert_eq!(fs::metadata(&made).unwrap().mode() & 0o777, FOLDER_MODE);
    assert_eq!(make(&["2026", "03"]).unwrap(), made);
    assert!(make(&["away", "new"]).is_err());
    assert!(!outside.join("new").exists());
    assert!(make(&[".."]).is_err());
    assert!(make_folder(&dir.path().join("gone"), &["a".into()]).is_err());
}
