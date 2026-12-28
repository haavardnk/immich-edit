use std::collections::HashSet;

use crate::services::imports::ImportPreset;

const MAX_PRESETS: usize = 50;
const MAX_NAME_CHARS: usize = 80;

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
        preset.options.check()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::services::imports::ImportOptions;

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

    fn credited(creator: &str) -> ImportPreset {
        let mut credited = preset("Trip", "{name}");
        credited.options.creator = Some(creator.into());
        credited
    }

    #[test]
    fn presets_need_their_own_name_and_a_valid_template() {
        assert!(presets(&[preset("Trip", "{date}_{name}"), preset("Studio", "{name}")]).is_ok());
        for bad in [
            vec![preset(" ", "{name}")],
            vec![preset("Trip", "{name}"), preset("trip ", "{name}")],
            vec![preset("Trip", "{preset}")],
            vec![credited(&"n".repeat(201))],
            vec![credited("A\0B")],
        ] {
            assert!(presets(&bad).is_err(), "{bad:?}");
        }
    }
}
