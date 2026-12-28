use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathMap(Vec<(PathBuf, PathBuf)>);

fn plain(path: &Path) -> bool {
    path.is_absolute() && !path.components().any(|part| part == Component::ParentDir)
}

impl PathMap {
    pub fn local(&self, immich: &Path) -> Option<PathBuf> {
        if !plain(immich) {
            return None;
        }
        let mapped = self
            .0
            .iter()
            .filter_map(|(from, to)| Some((from, to, immich.strip_prefix(from).ok()?)))
            .max_by_key(|(from, ..)| from.components().count());
        Some(match mapped {
            Some((_, to, rest)) if rest.as_os_str().is_empty() => to.clone(),
            Some((_, to, rest)) => to.join(rest),
            None => immich.to_path_buf(),
        })
    }

    pub fn entries(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|(from, to)| format!("{}={}", from.display(), to.display()))
            .collect()
    }
}

impl FromStr for PathMap {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, String> {
        raw.split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(|entry| {
                let (from, to) = entry.split_once('=').ok_or_else(|| entry.to_string())?;
                let pair = (PathBuf::from(from.trim()), PathBuf::from(to.trim()));
                if plain(&pair.0) && plain(&pair.1) {
                    Ok(pair)
                } else {
                    Err(entry.to_string())
                }
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(map: &str, path: &str) -> Option<PathBuf> {
        map.parse::<PathMap>().unwrap().local(Path::new(path))
    }

    #[test]
    fn an_unmapped_path_stays_the_same() {
        assert_eq!(local("", "/mnt/photos"), Some("/mnt/photos".into()));
        assert_eq!(
            local("/mnt/photos=/media", "/mnt/photos-old"),
            Some("/mnt/photos-old".into())
        );
    }

    #[test]
    fn the_longest_match_wins() {
        let map = "/mnt=/a, /mnt/photos=/b";
        assert_eq!(local(map, "/mnt/photos/2026"), Some("/b/2026".into()));
        assert_eq!(local(map, "/mnt/photos"), Some("/b".into()));
        assert_eq!(local(map, "/mnt/other"), Some("/a/other".into()));
    }

    #[test]
    fn paths_that_are_not_absolute_and_plain_are_refused() {
        assert_eq!(local("", "photos"), None);
        assert_eq!(local("", "/mnt/../data"), None);
        for map in ["/mnt/photos", "photos=/mnt", "/mnt=media", "/mnt=/a/../b"] {
            assert_eq!(map.parse::<PathMap>(), Err(map.to_string()));
        }
    }
}
