mod entries;
mod parts;
mod semantic;

use crate::model::{ModelInput, ModelKind};

pub use entries::CATALOG;
pub use parts::{
    FACE_PHRASE, PART_GROUPS, PARTS, PERSON_PHRASE, Part, PartGroup, PartRegion, part,
};
pub use semantic::{
    SEMANTIC_CLASSES, SEMANTIC_GROUPS, SemanticClass, SemanticGroup, semantic_class, semantic_ids,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Recommended,
    Optional,
    Alternative,
    LowMemory,
}

impl Tier {
    pub fn is_default(self) -> bool {
        matches!(self, Tier::Recommended | Tier::Optional)
    }
}

#[derive(Debug, Clone)]
pub struct Cost {
    pub gpu_ms: u32,
    pub gpu_mb: u32,
    pub cpu_ms: u32,
    pub cpu_mb: u32,
}

#[derive(Debug, Clone)]
pub struct CatalogFile {
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ModelKind,
    pub tier: Tier,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
    pub extra: &'static [CatalogFile],
    pub licence_url: Option<&'static str>,
    pub requires_acceptance: bool,
    pub licence_terms: Option<&'static str>,
    pub gpu_only: bool,
    pub license: &'static str,
    pub source: &'static str,
    pub notes: &'static str,
    pub input: ModelInput,
    pub cost: Cost,
}

impl CatalogEntry {
    pub fn file_count(&self) -> usize {
        1 + self.extra.len()
    }

    pub fn total_bytes(&self) -> u64 {
        self.size_bytes + self.extra.iter().map(|f| f.size_bytes).sum::<u64>()
    }
}

pub const KINDS: &[ModelKind] = &[
    ModelKind::Subject,
    ModelKind::Sky,
    ModelKind::Depth,
    ModelKind::Semantic,
    ModelKind::Click,
    ModelKind::Parts,
    ModelKind::Denoise,
];

pub fn find(id: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|e| e.id == id)
}

pub fn for_kind(kind: ModelKind) -> impl Iterator<Item = &'static CatalogEntry> {
    CATALOG.iter().filter(move |e| e.kind == kind)
}

pub fn default_for(kind: ModelKind) -> Option<&'static CatalogEntry> {
    for_kind(kind).find(|e| e.tier.is_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = CATALOG.iter().map(|e| e.id).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }

    #[test]
    fn every_kind_has_exactly_one_default() {
        for kind in KINDS {
            let n = for_kind(*kind).filter(|e| e.tier.is_default()).count();
            assert_eq!(n, 1, "{} has {n} default entries", kind.as_str());
        }
    }

    #[test]
    fn hashes_are_well_formed() {
        for e in CATALOG {
            assert_eq!(e.sha256.len(), 64, "{}", e.id);
            assert!(e.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{}", e.id);
            assert!(e.size_bytes > 0, "{}", e.id);
            assert!(e.url.starts_with("https://"), "{}", e.id);
            for (i, file) in e.extra.iter().enumerate() {
                assert_eq!(file.sha256.len(), 64, "{} extra {i}", e.id);
                assert!(
                    file.sha256.chars().all(|c| c.is_ascii_hexdigit()),
                    "{} extra {i}",
                    e.id
                );
                assert!(file.size_bytes > 0, "{} extra {i}", e.id);
                assert!(file.url.starts_with("https://"), "{} extra {i}", e.id);
            }
            let mut hashes: Vec<&str> = std::iter::once(e.sha256)
                .chain(e.extra.iter().map(|f| f.sha256))
                .collect();
            hashes.sort_unstable();
            hashes.dedup();
            assert_eq!(hashes.len(), e.extra.len() + 1, "{} repeats a file", e.id);
        }
    }

    #[test]
    fn licence_gates_are_consistent() {
        for e in CATALOG {
            assert_eq!(e.requires_acceptance, e.licence_terms.is_some(), "{}", e.id);
            if e.requires_acceptance {
                assert!(
                    e.licence_url.is_some_and(|u| u.starts_with("https://")),
                    "{}",
                    e.id
                );
            }
        }
        let sam3 = find("sam3_parts").unwrap();
        assert_eq!(sam3.kind, ModelKind::Parts);
        assert_eq!(sam3.tier, Tier::Optional);
        assert!(sam3.requires_acceptance && sam3.gpu_only);
        assert_eq!(sam3.extra.len(), 2);
        assert_eq!(sam3.file_count(), 3);
        assert_eq!(sam3.total_bytes(), 908_762_234 + 129_854_990 + 524_962);
        assert!(
            CATALOG
                .iter()
                .filter(|e| e.id != "sam3_parts")
                .all(|e| !e.requires_acceptance && !e.gpu_only)
        );
    }

    #[test]
    fn subject_default_is_birefnet() {
        assert_eq!(default_for(ModelKind::Subject).unwrap().id, "birefnet_lite");
    }

    #[test]
    fn scene_default_is_eomt_and_every_scene_row_names_its_labels() {
        assert_eq!(default_for(ModelKind::Semantic).unwrap().id, "eomt_s_coco");
        for e in for_kind(ModelKind::Semantic) {
            assert!(e.input.image().unwrap().labels.is_some(), "{}", e.id);
        }
    }

    #[test]
    fn only_denoise_rows_take_raw_tiles() {
        for e in CATALOG {
            let tiled = e.input.image().is_none();
            assert_eq!(tiled, e.kind == ModelKind::Denoise, "{}", e.id);
            if let Some(spec) = e.input.image() {
                assert_eq!(spec.kind, e.kind, "{}", e.id);
            }
        }
    }
}
