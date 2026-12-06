use crate::model::LabelSet;

pub struct SemanticClass {
    pub id: &'static str,
    pub name: &'static str,
    pub ade: &'static [usize],
    pub coco: &'static [usize],
}

impl SemanticClass {
    pub fn ids(&self, labels: LabelSet) -> &'static [usize] {
        match labels {
            LabelSet::Ade20k => self.ade,
            LabelSet::CocoPanoptic => self.coco,
        }
    }
}

pub const SEMANTIC_CLASSES: &[SemanticClass] = &[
    SemanticClass {
        id: "sky",
        name: "Sky",
        ade: &[2],
        coco: &[119],
    },
    SemanticClass {
        id: "water",
        name: "Water",
        ade: &[21, 60, 109, 113, 128],
        coco: &[99, 113],
    },
    SemanticClass {
        id: "sea",
        name: "Sea",
        ade: &[26],
        coco: &[103],
    },
    SemanticClass {
        id: "tree",
        name: "Trees",
        ade: &[4],
        coco: &[116],
    },
    SemanticClass {
        id: "grass",
        name: "Grass",
        ade: &[9],
        coco: &[125],
    },
    SemanticClass {
        id: "plant",
        name: "Plants",
        ade: &[17],
        coco: &[58, 88],
    },
    SemanticClass {
        id: "mountain",
        name: "Mountain",
        ade: &[16],
        coco: &[124],
    },
    SemanticClass {
        id: "rock",
        name: "Rock",
        ade: &[34],
        coco: &[130],
    },
    SemanticClass {
        id: "sand",
        name: "Sand",
        ade: &[46],
        coco: &[102],
    },
    SemanticClass {
        id: "earth",
        name: "Ground",
        ade: &[13],
        coco: &[126, 90],
    },
    SemanticClass {
        id: "building",
        name: "Buildings",
        ade: &[1],
        coco: &[129, 91, 101],
    },
    SemanticClass {
        id: "road",
        name: "Road",
        ade: &[6],
        coco: &[100],
    },
    SemanticClass {
        id: "person",
        name: "People",
        ade: &[12],
        coco: &[0],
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
            let coco = class.ids(LabelSet::CocoPanoptic);
            assert!(!coco.is_empty(), "{} has no COCO ids", class.id);
            assert!(
                coco.iter().all(|&c| c < 133),
                "{} is outside COCO panoptic",
                class.id
            );
            assert_eq!(semantic_class(class.id).map(|c| c.id), Some(class.id));
        }
        assert_eq!(semantic_class("sky").unwrap().ids(LabelSet::Ade20k), &[2]);
        assert_eq!(
            semantic_class("sky").unwrap().ids(LabelSet::CocoPanoptic),
            &[119]
        );
        assert_eq!(
            semantic_class("water").unwrap().ids(LabelSet::Ade20k),
            &[21, 60, 109, 113, 128]
        );
        assert!(semantic_class("nope").is_none());
    }
}
