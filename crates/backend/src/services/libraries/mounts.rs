use std::path::{Path, PathBuf};

const MOUNT_POINT_FIELD: usize = 4;

pub fn mount_points() -> Vec<PathBuf> {
    std::fs::read_to_string("/proc/self/mountinfo")
        .map(|table| parse(&table))
        .unwrap_or_default()
}

fn parse(table: &str) -> Vec<PathBuf> {
    table
        .lines()
        .filter_map(|line| line.split(' ').nth(MOUNT_POINT_FIELD))
        .map(|path| PathBuf::from(path.replace("\\040", " ")))
        .collect()
}

pub fn shares_data(path: &Path, data_dir: &Path, mounts: &[PathBuf]) -> bool {
    if data_dir.starts_with(path) {
        return true;
    }
    let own_mount = |mount: &PathBuf| {
        mount != data_dir && mount.starts_with(data_dir) && path.starts_with(mount)
    };
    path.starts_with(data_dir) && !mounts.iter().any(own_mount)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "\
24 1 0:22 / / rw - overlay overlay rw
31 24 8:1 /srv/edit /data rw,relatime - ext4 /dev/sda1 rw
32 31 8:1 /srv/photos /data/my\\040photos rw,relatime - ext4 /dev/sda1 rw";

    fn shares(path: &str) -> bool {
        shares_data(Path::new(path), Path::new("/data"), &parse(TABLE))
    }

    #[test]
    fn folders_with_the_app_data_are_found() {
        assert!(shares("/"));
        assert!(shares("/data"));
        assert!(shares("/data/imports"));
    }

    #[test]
    fn other_folders_and_mounts_inside_the_data_folder_are_not() {
        assert!(!shares("/mnt/photos"));
        assert!(!shares("/database"));
        assert!(!shares("/data/my photos"));
        assert!(!shares("/data/my photos/2026"));
    }
}
