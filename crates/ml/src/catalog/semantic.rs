use crate::model::LabelSet;

pub struct SemanticGroup {
    pub id: &'static str,
    pub name: &'static str,
}

pub struct SemanticClass {
    pub id: &'static str,
    pub name: &'static str,
    pub group: Option<&'static SemanticGroup>,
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

    pub fn supports(&self, labels: LabelSet) -> bool {
        !self.ids(labels).is_empty()
    }

    pub fn available(&self, labels: Option<LabelSet>) -> bool {
        labels.is_none_or(|labels| self.supports(labels))
    }
}

const LANDSCAPE: SemanticGroup = SemanticGroup {
    id: "landscape",
    name: "Landscape",
};

const PLANTS: SemanticGroup = SemanticGroup {
    id: "plants",
    name: "Plants",
};

const BUILDINGS: SemanticGroup = SemanticGroup {
    id: "buildings",
    name: "Buildings & streets",
};

const ANIMALS: SemanticGroup = SemanticGroup {
    id: "animals",
    name: "Animals & vehicles",
};

pub const SEMANTIC_GROUPS: &[SemanticGroup] = &[LANDSCAPE, PLANTS, BUILDINGS, ANIMALS];

pub const SEMANTIC_CLASSES: &[SemanticClass] = &[
    SemanticClass {
        id: "sky",
        name: "Sky",
        group: Some(&LANDSCAPE),
        ade: &[2],
        coco: &[119],
    },
    SemanticClass {
        id: "water",
        name: "Water",
        group: Some(&LANDSCAPE),
        ade: &[21, 60, 109, 113, 128],
        coco: &[99, 113],
    },
    SemanticClass {
        id: "sea",
        name: "Sea",
        group: Some(&LANDSCAPE),
        ade: &[26],
        coco: &[103],
    },
    SemanticClass {
        id: "mountain",
        name: "Mountain",
        group: Some(&LANDSCAPE),
        ade: &[16],
        coco: &[124],
    },
    SemanticClass {
        id: "rock",
        name: "Rock",
        group: Some(&LANDSCAPE),
        ade: &[34],
        coco: &[130],
    },
    SemanticClass {
        id: "sand",
        name: "Sand",
        group: Some(&LANDSCAPE),
        ade: &[46],
        coco: &[102],
    },
    SemanticClass {
        id: "earth",
        name: "Ground",
        group: Some(&LANDSCAPE),
        ade: &[13],
        coco: &[126, 90],
    },
    SemanticClass {
        id: "snow",
        name: "Snow",
        group: Some(&LANDSCAPE),
        ade: &[],
        coco: &[105],
    },
    SemanticClass {
        id: "tree",
        name: "Trees",
        group: Some(&PLANTS),
        ade: &[4],
        coco: &[116],
    },
    SemanticClass {
        id: "grass",
        name: "Grass",
        group: Some(&PLANTS),
        ade: &[9],
        coco: &[125],
    },
    SemanticClass {
        id: "plant",
        name: "Plants",
        group: Some(&PLANTS),
        ade: &[17],
        coco: &[58],
    },
    SemanticClass {
        id: "flower",
        name: "Flowers",
        group: Some(&PLANTS),
        ade: &[66],
        coco: &[88],
    },
    SemanticClass {
        id: "building",
        name: "Buildings",
        group: Some(&BUILDINGS),
        ade: &[1],
        coco: &[129, 91, 101],
    },
    SemanticClass {
        id: "wall",
        name: "Walls",
        group: Some(&BUILDINGS),
        ade: &[0],
        coco: &[109, 110, 111, 112, 131],
    },
    SemanticClass {
        id: "floor",
        name: "Floor",
        group: Some(&BUILDINGS),
        ade: &[3, 28],
        coco: &[87, 122, 132],
    },
    SemanticClass {
        id: "road",
        name: "Road",
        group: Some(&BUILDINGS),
        ade: &[6],
        coco: &[100],
    },
    SemanticClass {
        id: "pavement",
        name: "Pavement",
        group: Some(&BUILDINGS),
        ade: &[11],
        coco: &[123],
    },
    SemanticClass {
        id: "bridge",
        name: "Bridge",
        group: Some(&BUILDINGS),
        ade: &[61],
        coco: &[82],
    },
    SemanticClass {
        id: "fence",
        name: "Fence",
        group: Some(&BUILDINGS),
        ade: &[32],
        coco: &[117],
    },
    SemanticClass {
        id: "person",
        name: "People",
        group: None,
        ade: &[12],
        coco: &[0],
    },
    SemanticClass {
        id: "animals",
        name: "Animals",
        group: Some(&ANIMALS),
        ade: &[126],
        coco: &[14, 15, 16, 17, 18, 19, 20, 21, 22, 23],
    },
    SemanticClass {
        id: "vehicles",
        name: "Vehicles",
        group: Some(&ANIMALS),
        ade: &[20, 76, 80, 83, 90, 102, 103, 116, 127],
        coco: &[1, 2, 3, 4, 5, 6, 7, 8],
    },
];

pub fn semantic_class(id: &str) -> Option<&'static SemanticClass> {
    SEMANTIC_CLASSES.iter().find(|c| c.id == id)
}

pub fn semantic_ids(id: &str, labels: LabelSet) -> Option<&'static [usize]> {
    semantic_class(id)
        .filter(|c| c.supports(labels))
        .map(|c| c.ids(labels))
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

    #[test]
    fn semantic_classes_follow_group_order() {
        let order: Vec<usize> = SEMANTIC_CLASSES
            .iter()
            .filter_map(|class| {
                class.group.map(|group| {
                    SEMANTIC_GROUPS
                        .iter()
                        .position(|g| g.id == group.id)
                        .unwrap_or_else(|| panic!("{} has an unknown group", class.id))
                })
            })
            .collect();
        assert!(order.is_sorted(), "classes must be listed in group order");
        for (index, group) in SEMANTIC_GROUPS.iter().enumerate() {
            assert!(order.contains(&index), "{} has no classes", group.id);
        }
    }

    #[test]
    fn people_stay_in_the_catalog_outside_every_group() {
        let person = semantic_class("person").unwrap();
        assert!(person.group.is_none());
        assert_eq!(person.ids(LabelSet::CocoPanoptic), &[0]);
        let animals = semantic_class("animals").unwrap();
        assert_eq!(animals.group.map(|g| g.name), Some("Animals & vehicles"));
        assert_eq!(
            semantic_class("vehicles").unwrap().group.map(|g| g.id),
            Some("animals")
        );
        assert_eq!(
            SEMANTIC_GROUPS.iter().map(|g| g.id).collect::<Vec<_>>(),
            ["landscape", "plants", "buildings", "animals"]
        );
    }

    #[test]
    fn snow_needs_coco_labels() {
        let snow = semantic_class("snow").unwrap();
        assert!(!snow.supports(LabelSet::Ade20k));
        assert!(snow.supports(LabelSet::CocoPanoptic));
        let available = |labels| {
            SEMANTIC_CLASSES
                .iter()
                .filter(|c| c.available(labels))
                .count()
        };
        assert_eq!(
            available(Some(LabelSet::Ade20k)),
            SEMANTIC_CLASSES.len() - 1
        );
        assert_eq!(
            available(Some(LabelSet::CocoPanoptic)),
            SEMANTIC_CLASSES.len()
        );
        assert_eq!(available(None), SEMANTIC_CLASSES.len());
        assert_eq!(semantic_ids("snow", LabelSet::Ade20k), None);
        assert_eq!(
            semantic_ids("snow", LabelSet::CocoPanoptic),
            Some(&[105][..])
        );
        assert_eq!(semantic_ids("nope", LabelSet::CocoPanoptic), None);
    }
}
