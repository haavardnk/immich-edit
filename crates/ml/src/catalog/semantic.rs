use crate::model::LabelSet;

pub struct SemanticClass {
    pub id: &'static str,
    pub name: &'static str,
    pub ade: &'static [usize],
}

impl SemanticClass {
    pub fn ids(&self, labels: LabelSet) -> &'static [usize] {
        match labels {
            LabelSet::Ade20k => self.ade,
        }
    }
}

pub const SEMANTIC_CLASSES: &[SemanticClass] = &[
    SemanticClass {
        id: "sky",
        name: "Sky",
        ade: &[2],
    },
    SemanticClass {
        id: "water",
        name: "Water",
        ade: &[21],
    },
    SemanticClass {
        id: "sea",
        name: "Sea",
        ade: &[26],
    },
    SemanticClass {
        id: "tree",
        name: "Trees",
        ade: &[4],
    },
    SemanticClass {
        id: "grass",
        name: "Grass",
        ade: &[9],
    },
    SemanticClass {
        id: "plant",
        name: "Plants",
        ade: &[17],
    },
    SemanticClass {
        id: "mountain",
        name: "Mountain",
        ade: &[16],
    },
    SemanticClass {
        id: "rock",
        name: "Rock",
        ade: &[34],
    },
    SemanticClass {
        id: "sand",
        name: "Sand",
        ade: &[46],
    },
    SemanticClass {
        id: "earth",
        name: "Ground",
        ade: &[13],
    },
    SemanticClass {
        id: "building",
        name: "Buildings",
        ade: &[1],
    },
    SemanticClass {
        id: "road",
        name: "Road",
        ade: &[6],
    },
    SemanticClass {
        id: "person",
        name: "People",
        ade: &[12],
    },
];

pub fn semantic_class(id: &str) -> Option<&'static SemanticClass> {
    SEMANTIC_CLASSES.iter().find(|c| c.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_classes_are_unique_and_resolvable() {
        let mut ids: Vec<&str> = SEMANTIC_CLASSES.iter().map(|c| c.id).collect();
        let count = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), count, "class ids must be unique");
        for class in SEMANTIC_CLASSES {
            let ade = class.ids(LabelSet::Ade20k);
            assert!(!ade.is_empty(), "{} has no ADE20K ids", class.id);
            assert!(
                ade.iter().all(|&c| c < 150),
                "{} is outside ADE20K",
                class.id
            );
            assert_eq!(semantic_class(class.id).map(|c| c.id), Some(class.id));
        }
        assert_eq!(semantic_class("sky").unwrap().ids(LabelSet::Ade20k), &[2]);
        assert!(semantic_class("nope").is_none());
    }
}
