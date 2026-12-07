use ml::catalog;
use serde::Serialize;

#[derive(Serialize)]
pub struct PartView {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
}

#[derive(Serialize)]
pub struct PartGroupView {
    pub id: &'static str,
    pub name: &'static str,
}

pub fn parts() -> Vec<PartView> {
    catalog::PARTS
        .iter()
        .map(|p| PartView {
            id: p.id,
            name: p.name,
            group: p.group.id,
        })
        .collect()
}

pub fn part_groups() -> Vec<PartGroupView> {
    catalog::PART_GROUPS
        .iter()
        .map(|g| PartGroupView {
            id: g.id,
            name: g.name,
        })
        .collect()
}
