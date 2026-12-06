use crate::model::LabelSet;

pub struct SemanticGroup {
    pub id: &'static str,
    pub name: &'static str,
}

pub struct SemanticClass {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static SemanticGroup,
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

const PEOPLE: SemanticGroup = SemanticGroup {
    id: "people",
    name: "People, animals & vehicles",
};

pub const SEMANTIC_GROUPS: &[SemanticGroup] = &[LANDSCAPE, PLANTS, BUILDINGS, PEOPLE];

pub const SEMANTIC_CLASSES: &[SemanticClass] = &[
    SemanticClass {
        id: "sky",
        name: "Sky",
        group: &LANDSCAPE,
        ade: &[2],
        coco: &[119],
    },
    SemanticClass {
        id: "water",
        name: "Water",
        group: &LANDSCAPE,
        ade: &[21, 60, 109, 113, 128],
        coco: &[99, 113],
    },
    SemanticClass {
        id: "sea",
        name: "Sea",
        group: &LANDSCAPE,
        ade: &[26],
        coco: &[103],
    },
    SemanticClass {
        id: "mountain",
        name: "Mountain",
        group: &LANDSCAPE,
        ade: &[16],
        coco: &[124],
    },
    SemanticClass {
        id: "rock",
        name: "Rock",
        group: &LANDSCAPE,
        ade: &[34],
        coco: &[130],
    },
    SemanticClass {
        id: "sand",
        name: "Sand",
        group: &LANDSCAPE,
        ade: &[46],
        coco: &[102],
    },
    SemanticClass {
        id: "earth",
        name: "Ground",
        group: &LANDSCAPE,
        ade: &[13],
        coco: &[126, 90],
    },
    SemanticClass {
        id: "snow",
        name: "Snow",
        group: &LANDSCAPE,
        ade: &[],
        coco: &[105],
    },
    SemanticClass {
        id: "tree",
        name: "Trees",
        group: &PLANTS,
        ade: &[4],
        coco: &[116],
    },
    SemanticClass {
        id: "grass",
        name: "Grass",
        group: &PLANTS,
        ade: &[9],
        coco: &[125],
    },
    SemanticClass {
        id: "plant",
        name: "Plants",
        group: &PLANTS,
        ade: &[17],
        coco: &[58],
    },
    SemanticClass {
        id: "flower",
        name: "Flowers",
        group: &PLANTS,
        ade: &[66],
        coco: &[88],
    },
    SemanticClass {
        id: "building",
        name: "Buildings",
        group: &BUILDINGS,
        ade: &[1],
        coco: &[129, 91, 101],
    },
    SemanticClass {
        id: "wall",
        name: "Walls",
        group: &BUILDINGS,
        ade: &[0],
        coco: &[109, 110, 111, 112, 131],
    },
    SemanticClass {
        id: "floor",
        name: "Floor",
        group: &BUILDINGS,
        ade: &[3, 28],
        coco: &[87, 122, 132],
    },
    SemanticClass {
        id: "road",
        name: "Road",
        group: &BUILDINGS,
        ade: &[6],
        coco: &[100],
    },
    SemanticClass {
        id: "pavement",
        name: "Pavement",
        group: &BUILDINGS,
        ade: &[11],
        coco: &[123],
    },
    SemanticClass {
        id: "bridge",
        name: "Bridge",
        group: &BUILDINGS,
        ade: &[61],
        coco: &[82],
    },
    SemanticClass {
        id: "fence",
        name: "Fence",
        group: &BUILDINGS,
        ade: &[32],
        coco: &[117],
    },
    SemanticClass {
        id: "person",
        name: "People",
        group: &PEOPLE,
        ade: &[12],
        coco: &[0],
    },
    SemanticClass {
        id: "animals",
        name: "Animals",
        group: &PEOPLE,
        ade: &[126],
        coco: &[14, 15, 16, 17, 18, 19, 20, 21, 22, 23],
    },
    SemanticClass {
        id: "vehicles",
        name: "Vehicles",
        group: &PEOPLE,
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
            .map(|class| {
                SEMANTIC_GROUPS
                    .iter()
                    .position(|g| g.id == class.group.id)
                    .unwrap_or_else(|| panic!("{} has an unknown group", class.id))
            })
            .collect();
        assert!(order.is_sorted(), "classes must be listed in group order");
        for (index, group) in SEMANTIC_GROUPS.iter().enumerate() {
            assert!(order.contains(&index), "{} has no classes", group.id);
        }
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
