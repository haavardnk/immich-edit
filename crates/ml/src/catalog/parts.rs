pub const PERSON_PHRASE: &str = "person";
pub const FACE_PHRASE: &str = "face";

pub struct PartGroup {
    pub id: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartRegion {
    Face,
    Body,
}

pub struct Part {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static PartGroup,
    pub phrase: &'static str,
    pub noun: &'static str,
    pub region: PartRegion,
}

const FACE: PartGroup = PartGroup {
    id: "face",
    name: "Face",
};

const BODY: PartGroup = PartGroup {
    id: "body",
    name: "Body",
};

const CLOTHING: PartGroup = PartGroup {
    id: "clothing",
    name: "Clothing",
};

pub const PART_GROUPS: &[PartGroup] = &[FACE, BODY, CLOTHING];

const fn face(
    id: &'static str,
    name: &'static str,
    phrase: &'static str,
    noun: &'static str,
) -> Part {
    Part {
        id,
        name,
        group: &FACE,
        phrase,
        noun,
        region: PartRegion::Face,
    }
}

const fn body(
    id: &'static str,
    name: &'static str,
    group: &'static PartGroup,
    phrase: &'static str,
    noun: &'static str,
) -> Part {
    Part {
        id,
        name,
        group,
        phrase,
        noun,
        region: PartRegion::Body,
    }
}

pub const PARTS: &[Part] = &[
    face("face", "Face", "face", "face"),
    face("face_skin", "Face skin", "facial skin", "face skin"),
    face("eyes", "Eyes", "eyes", "eyes"),
    face("iris", "Iris", "iris of the eye", "iris"),
    face("eyebrows", "Eyebrows", "eyebrows", "eyebrows"),
    face("lips", "Lips", "lips", "lips"),
    face("teeth", "Teeth", "teeth", "teeth"),
    face("mouth", "Mouth", "mouth", "mouth"),
    body("skin", "Skin", &BODY, "skin", "skin"),
    body("hair", "Hair", &BODY, "hair", "hair"),
    body("hands", "Hands", &BODY, "hands", "hands"),
    body(
        "clothing",
        "All clothing",
        &CLOTHING,
        "clothing",
        "clothing",
    ),
    body(
        "upper_clothing",
        "Upper body",
        &CLOTHING,
        "upper body clothing",
        "upper body clothing",
    ),
    body(
        "lower_clothing",
        "Lower body",
        &CLOTHING,
        "lower body clothing",
        "lower body clothing",
    ),
    body("shoes", "Shoes", &CLOTHING, "shoes", "shoes"),
];

pub fn part(id: &str) -> Option<&'static Part> {
    PARTS.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_unique_and_grouped_in_menu_order() {
        let mut ids: Vec<&str> = PARTS.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), PARTS.len());
        let order: Vec<usize> = PARTS
            .iter()
            .map(|p| PART_GROUPS.iter().position(|g| g.id == p.group.id).unwrap())
            .collect();
        assert!(order.is_sorted(), "{order:?}");
    }

    #[test]
    fn only_the_face_group_uses_the_face_region() {
        for p in PARTS {
            assert_eq!(
                p.region == PartRegion::Face,
                p.group.id == "face",
                "{}",
                p.id
            );
        }
        assert_eq!(part("iris").unwrap().phrase, "iris of the eye");
        assert!(part("person").is_none());
        assert!(part("nope").is_none());
    }
}
