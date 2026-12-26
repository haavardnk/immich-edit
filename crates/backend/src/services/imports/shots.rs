use std::collections::HashMap;

const RAW: &[&str] = &[
    "3fr", "ari", "arw", "cap", "cin", "cr2", "cr3", "crw", "dcr", "dng", "erf", "fff", "iiq",
    "k25", "kdc", "mrw", "nef", "nrw", "orf", "ori", "pef", "raf", "raw", "rw2", "rwl", "sr2",
    "srf", "srw", "x3f",
];
const VIDEO: &[&str] = &[
    "3gp", "3gpp", "avi", "flv", "insv", "m2t", "m2ts", "m4v", "mkv", "mov", "mp4", "mpe", "mpeg",
    "mpg", "mts", "mxf", "ts", "vob", "webm", "wmv",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Raw,
    Image,
    Video,
    Sidecar,
}

impl FileKind {
    pub fn of(path: &str) -> Self {
        let extension = split(path).1.to_ascii_lowercase();
        match extension.as_str() {
            "xmp" => Self::Sidecar,
            raw if RAW.contains(&raw) => Self::Raw,
            video if VIDEO.contains(&video) => Self::Video,
            _ => Self::Image,
        }
    }
}

fn split(path: &str) -> (&str, &str) {
    let name_start = path.rfind('/').map_or(0, |at| at + 1);
    match path[name_start..].rfind('.') {
        Some(dot) if dot > 0 => (&path[..name_start + dot], &path[name_start + dot + 1..]),
        _ => (path, ""),
    }
}

pub fn assign_shots(paths: &[&str]) -> Result<Vec<i64>, String> {
    let mut shots: HashMap<String, i64> = HashMap::new();
    let mut by_file: HashMap<String, i64> = HashMap::new();
    let photos = paths
        .iter()
        .filter(|path| FileKind::of(path) != FileKind::Sidecar);
    for path in photos {
        let next = shots.len() as i64 + 1;
        let shot = *shots.entry(split(path).0.to_lowercase()).or_insert(next);
        by_file.insert(path.to_lowercase(), shot);
    }
    paths
        .iter()
        .map(|path| {
            let whole = path.to_lowercase();
            let stem = split(path).0.to_lowercase();
            by_file
                .get(&whole)
                .or_else(|| by_file.get(&stem))
                .or_else(|| shots.get(&stem))
                .copied()
                .ok_or_else(|| format!("{path} has no photo beside it"))
        })
        .collect()
}

pub fn sidecar_target<'a>(sidecar: &str, photos: &[&'a str]) -> Option<&'a str> {
    let stem = split(sidecar).0;
    photos
        .iter()
        .find(|photo| photo.eq_ignore_ascii_case(stem))
        .or_else(|| {
            photos
                .iter()
                .find(|photo| FileKind::of(photo) == FileKind::Raw)
        })
        .or_else(|| photos.first())
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_name_in_one_folder_is_one_shot() {
        let paths = [
            "A/IMG_1.CR3",
            "A/IMG_1.jpg",
            "B/IMG_1.CR3",
            "A/img_1.xmp",
            "B/IMG_1.CR3.xmp",
        ];
        assert_eq!(assign_shots(&paths), Ok(vec![1, 1, 2, 1, 2]));
        assert!(assign_shots(&["A/IMG_1.CR3", "A/IMG_2.xmp"]).is_err());
    }

    #[test]
    fn a_sidecar_goes_to_the_file_it_names_then_the_raw() {
        let photos = ["A/1.JPG", "A/1.NEF"];
        for (sidecar, target) in [
            ("A/1.xmp", "A/1.NEF"),
            ("A/1.jpg.xmp", "A/1.JPG"),
            ("A/1.NEF.XMP", "A/1.NEF"),
        ] {
            assert_eq!(sidecar_target(sidecar, &photos), Some(target), "{sidecar}");
        }
        assert_eq!(sidecar_target("A/1.xmp", &["A/1.JPG"]), Some("A/1.JPG"));
        assert_eq!(sidecar_target("A/1.xmp", &[]), None);
    }

    #[test]
    fn a_dot_in_a_folder_name_is_no_extension() {
        assert_eq!(FileKind::of("a.xmp/IMG"), FileKind::Image);
    }
}
