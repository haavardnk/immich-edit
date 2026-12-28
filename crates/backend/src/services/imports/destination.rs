use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const MAX_PART_BYTES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Organize {
    Date,
    Card,
    Flat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Destination {
    pub library: Uuid,
    pub root: String,
    pub folder: String,
    pub organize: Organize,
    pub date_folders: String,
}

impl Destination {
    pub fn check(&self) -> Result<(), String> {
        parts(&self.folder)?;
        self.dated(NaiveDate::MAX).map(|_| ())
    }

    pub fn folder_for(
        &self,
        card_folder: &str,
        taken: Option<NaiveDate>,
    ) -> Result<Vec<String>, String> {
        let mut folder = parts(&self.folder)?;
        folder.extend(match self.organize {
            Organize::Flat => Vec::new(),
            Organize::Card => parts(card_folder)?,
            Organize::Date => taken.map_or_else(|| Ok(Vec::new()), |date| self.dated(date))?,
        });
        Ok(folder)
    }

    pub fn immich_path(&self, folder: &[String], name: &str) -> String {
        let mut path = self.root.trim_end_matches('/').to_string();
        for part in folder.iter().map(String::as_str).chain([name]) {
            path.push('/');
            path.push_str(part);
        }
        path
    }

    fn dated(&self, date: NaiveDate) -> Result<Vec<String>, String> {
        let folder = self
            .date_folders
            .replace("{yyyy}", &format!("{:04}", date.year()))
            .replace("{mm}", &format!("{:02}", date.month()))
            .replace("{dd}", &format!("{:02}", date.day()));
        if folder.contains(['{', '}']) {
            return Err("date folders: use {yyyy}, {mm} and {dd}".into());
        }
        parts(&folder)
    }
}

fn parts(folder: &str) -> Result<Vec<String>, String> {
    if folder.is_empty() {
        return Ok(Vec::new());
    }
    folder
        .split('/')
        .map(|part| {
            let refused = part.trim().is_empty()
                || part.starts_with('.')
                || part.contains("..")
                || part.len() > MAX_PART_BYTES
                || part.chars().any(|c| c == '\\' || c.is_control());
            if refused {
                Err(format!("{part:?} can't be a folder in a library"))
            } else {
                Ok(part.to_string())
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(folder: &str, organize: Organize, date_folders: &str) -> Destination {
        Destination {
            library: Uuid::nil(),
            root: "/mnt/photos/".into(),
            folder: folder.into(),
            organize,
            date_folders: date_folders.into(),
        }
    }

    fn folder(destination: &Destination) -> String {
        let taken = NaiveDate::from_ymd_opt(2026, 3, 7);
        let parts = destination.folder_for("DCIM/100CANON", taken).unwrap();
        destination.immich_path(&parts, "a.jpg")
    }

    #[test]
    fn photos_go_below_the_chosen_folder() {
        let date = "{yyyy}/{yyyy}-{mm}-{dd}";
        for (organize, expected) in [
            (Organize::Date, "/mnt/photos/Norway/2026/2026-03-07/a.jpg"),
            (Organize::Card, "/mnt/photos/Norway/DCIM/100CANON/a.jpg"),
            (Organize::Flat, "/mnt/photos/Norway/a.jpg"),
        ] {
            assert_eq!(folder(&to("Norway", organize, date)), expected);
        }
        assert_eq!(folder(&to("", Organize::Flat, date)), "/mnt/photos/a.jpg");
    }

    #[test]
    fn a_photo_without_a_date_stays_in_the_chosen_folder() {
        let destination = to("Norway", Organize::Date, "{yyyy}");
        assert_eq!(destination.folder_for("DCIM", None).unwrap(), ["Norway"]);
    }

    #[test]
    fn folders_that_leave_the_library_or_hide_photos_are_refused() {
        for folder in [
            "..", "a/../b", "/a", "a/", "a//b", ".hidden", "a\\b", "a\0b", " ",
        ] {
            let destination = to(folder, Organize::Flat, "{yyyy}");
            assert!(destination.check().is_err(), "{folder:?} is accepted");
        }
        for pattern in ["{yyyy}/../{mm}", "{year}", "/{yyyy}", ".{yyyy}"] {
            let destination = to("", Organize::Date, pattern);
            assert!(destination.check().is_err(), "{pattern:?} is accepted");
        }
        let card = to("", Organize::Card, "{yyyy}");
        assert!(card.folder_for(".Trashes/1", None).is_err());
    }
}
