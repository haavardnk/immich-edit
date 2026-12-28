use std::collections::HashSet;

use crate::services::imports::{IMPORT_NAMES, ImportOptions, ImportPreset};

const MAX_PRESETS: usize = 50;
const MAX_NAME_CHARS: usize = 80;
const MAX_IDS: usize = 100;

pub fn presets(presets: &[ImportPreset]) -> Result<(), String> {
    if presets.len() > MAX_PRESETS {
        return Err(format!("import_presets: at most {MAX_PRESETS} entries"));
    }
    let mut names = HashSet::with_capacity(presets.len());
    for preset in presets {
        let name = preset.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(format!(
                "import_presets: names must have 1 to {MAX_NAME_CHARS} characters"
            ));
        }
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(format!("import_presets: duplicate name {name:?}"));
        }
        options(&preset.options)?;
    }
    Ok(())
}

pub fn options(options: &ImportOptions) -> Result<(), String> {
    if options.album_ids.len() > MAX_IDS || options.tag_ids.len() > MAX_IDS {
        return Err(format!("import options: at most {MAX_IDS} albums or tags"));
    }
    IMPORT_NAMES
        .parse(options.filename_template.as_deref())
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn preset(name: &str, template: &str) -> ImportPreset {
        ImportPreset {
            id: Uuid::nil(),
            name: name.into(),
            options: ImportOptions {
                filename_template: Some(template.into()),
                ..ImportOptions::default()
            },
        }
    }

    #[test]
    fn presets_need_their_own_name_and_a_valid_template() {
        assert!(presets(&[preset("Trip", "{date}_{name}"), preset("Studio", "{name}")]).is_ok());
        for bad in [
            vec![preset(" ", "{name}")],
            vec![preset("Trip", "{name}"), preset("trip ", "{name}")],
            vec![preset("Trip", "{preset}")],
        ] {
            assert!(presets(&bad).is_err(), "{bad:?}");
        }
    }
}
