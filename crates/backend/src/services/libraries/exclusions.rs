use globset::{GlobBuilder, GlobMatcher};

pub struct Exclusions(Vec<GlobMatcher>);

impl Exclusions {
    pub fn new(patterns: &[String]) -> Self {
        Self(patterns.iter().filter_map(|raw| matcher(raw)).collect())
    }

    pub fn excluding(&self, path: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|matcher| matcher.is_match(path))
            .map(|matcher| matcher.glob().glob())
    }
}

fn matcher(pattern: &str) -> Option<GlobMatcher> {
    let built = GlobBuilder::new(pattern)
        .literal_separator(true)
        .case_insensitive(true)
        .build();
    match built {
        Ok(glob) => Some(glob.compile_matcher()),
        Err(error) => {
            tracing::warn!(%error, "read an exclusion pattern of an external library");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_patterns_immich_uses() {
        let patterns = ["**/@eaDir/**", "**/._*", "**/Raw/**", "**/*.{tif,TIFF}"];
        let exclusions = Exclusions::new(&patterns.map(String::from));
        for (path, pattern) in [
            ("/mnt/photos/raw/2026/a.jpg", Some("**/Raw/**")),
            ("/mnt/photos/2026/@eaDir/a.jpg", Some("**/@eaDir/**")),
            ("/mnt/photos/2026/a.TIF", Some("**/*.{tif,TIFF}")),
            ("/mnt/photos/rawtherapee/a.jpg", None),
            ("/mnt/photos/2026/a.jpg", None),
        ] {
            assert_eq!(exclusions.excluding(path), pattern, "{path}");
        }
    }
}
