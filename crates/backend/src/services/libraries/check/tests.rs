use std::os::unix::fs::PermissionsExt;

use tempfile::TempDir;

use super::*;

struct Place {
    root: TempDir,
}

impl Place {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for folder in ["data", "photos"] {
            fs::create_dir(root.path().join(folder)).unwrap();
        }
        fs::write(root.path().join("photos/a.jpg"), b"12345").unwrap();
        Self { root }
    }

    fn check(&self, path: &str, samples: Option<&[(&str, u64)]>, confirmed: bool) -> PathStatus {
        let map: PathMap = format!("/mnt={}", self.root.path().display())
            .parse()
            .unwrap();
        let samples = samples.map(|samples| {
            samples
                .iter()
                .map(|&(path, size)| Sample {
                    path: path.into(),
                    size,
                })
                .collect::<Vec<_>>()
        });
        let known = Known {
            samples: samples.as_deref(),
            confirmed,
        };
        check_path(path, &map, &self.root.path().join("data"), &known)
    }

    fn files(&self) -> Vec<String> {
        fs::read_dir(self.root.path().join("photos"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

const A: (&str, u64) = ("/mnt/photos/a.jpg", 5);

#[test]
fn a_folder_with_a_known_photo_is_ready_and_left_clean() {
    let place = Place::new();
    let gone = ("/mnt/photos/gone.jpg", 9);
    let status = place.check("/mnt/photos", Some(&[gone, A]), false);
    assert!(
        matches!(status, PathStatus::Ready { free } if free > 0),
        "{status:?}"
    );
    assert_eq!(place.files(), ["a.jpg"]);
}

#[test]
fn a_missing_folder_is_not_mounted() {
    let place = Place::new();
    for path in ["/mnt/other", "/mnt/photos/a.jpg"] {
        assert_eq!(place.check(path, Some(&[A]), false), PathStatus::NotMounted);
    }
}

#[test]
fn a_folder_without_the_known_photos_is_another_one() {
    let place = Place::new();
    let samples = [("/mnt/photos/a.jpg", 6), ("/mnt/photos/b.jpg", 5)];
    assert_eq!(
        place.check("/mnt/photos", Some(&samples), true),
        PathStatus::OtherFolder { known: 2 }
    );
}

#[test]
fn nothing_is_written_before_the_folder_is_known() {
    let place = Place::new();
    let photos = place.root.path().join("photos");
    let before = fs::metadata(&photos).unwrap().modified().unwrap();
    assert_eq!(
        place.check("/mnt/photos", None, true),
        PathStatus::OwnerNeeded
    );
    assert_eq!(
        place.check("/mnt/photos", Some(&[]), false),
        PathStatus::Empty
    );
    let elsewhere = [("/mnt/photos-2/a.jpg", 5)];
    assert_eq!(
        place.check("/mnt/photos", Some(&elsewhere), false),
        PathStatus::Empty
    );
    assert_eq!(fs::metadata(&photos).unwrap().modified().unwrap(), before);
    assert!(matches!(
        place.check("/mnt/photos", Some(&[]), true),
        PathStatus::Ready { .. }
    ));
}

#[test]
fn the_app_data_is_refused() {
    let place = Place::new();
    for path in ["/mnt", "/mnt/data"] {
        assert_eq!(place.check(path, Some(&[]), true), PathStatus::AppData);
    }
}

#[test]
fn a_folder_without_write_access_names_both_users() {
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let place = Place::new();
    let photos = place.root.path().join("photos");
    fs::set_permissions(&photos, fs::Permissions::from_mode(0o555)).unwrap();
    let status = place.check("/mnt/photos", Some(&[A]), false);
    fs::set_permissions(&photos, fs::Permissions::from_mode(0o755)).unwrap();
    let PathStatus::NoPermission { folder, process } = status else {
        panic!("{status:?}");
    };
    assert!(process.starts_with(&format!("{}:", unsafe { libc::geteuid() })));
    assert!(folder.is_some_and(|ids| ids.contains(':')));
}

#[test]
fn a_read_only_mount_is_told_apart() {
    let error = io::Error::from_raw_os_error(libc::EROFS);
    assert_eq!(refusal(&error, Path::new("/")), PathStatus::ReadOnly);
}
