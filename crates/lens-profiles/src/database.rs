use roxmltree::{Document, ParsingOptions};

use crate::model::{Camera, Lens, Mount};

mod bundled;
mod guess;
mod parse;

#[derive(Debug, Clone, Default)]
pub struct Database {
    pub cameras: Vec<Camera>,
    pub mounts: Vec<Mount>,
    pub lenses: Vec<Lens>,
    pub skipped: Vec<String>,
}

impl Database {
    pub fn bundled() -> Self {
        Self::parse(bundled::FILES)
    }

    pub fn parse(files: &[(&str, &str)]) -> Self {
        let mut database = Self::default();
        for (name, text) in files {
            let options = ParsingOptions {
                allow_dtd: true,
                ..ParsingOptions::default()
            };
            match Document::parse_with_options(text, options) {
                Ok(document) => parse::document(&document, name, &mut database),
                Err(error) => database.skipped.push(format!("{name}: {error}")),
            }
        }
        database.lenses.iter_mut().for_each(guess::fill);
        database
    }

    pub fn compat_mounts(&self, mount: &str) -> &[String] {
        self.mounts
            .iter()
            .find(|candidate| candidate.name == mount)
            .map_or(&[], |found| found.compat.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Distortion, FocalRange, Tca};

    const SAMPLE: &str = r#"<lensdatabase version="2">
        <mount><name>Sony E</name><compat>M42</compat></mount>
        <camera>
            <maker>Sony</maker>
            <model>ILCE-7M4</model>
            <model lang="en">Alpha 7 IV</model>
            <mount>Sony E</mount>
            <cropfactor>1.0</cropfactor>
        </camera>
        <camera><maker>Broken</maker><model>No mount</model><cropfactor>1</cropfactor></camera>
        <lens>
            <maker>Tamron</maker>
            <model>E 70-180mm F2.8 A056</model>
            <mount>Sony E</mount>
            <cropfactor>1.0</cropfactor>
            <aspect-ratio>4:3</aspect-ratio>
            <calibration>
                <!-- comment -->
                <distortion model="ptlens" focal="70" a="0.001" c="0.002"/>
                <distortion model="poly5" focal="180" k1="-0.01" k2="0.002"/>
                <tca model="linear" focal="70" kr="1.0002" kb="0.9998"/>
                <tca model="poly3" focal="180" vr="1.0001" br="-0.00001" vb="0.9999" cb="0.00002"/>
                <vignetting model="pa" focal="70" aperture="2.8" distance="10" k1="-0.5" k2="0.1" k3="-0.02"/>
            </calibration>
        </lens>
        <lens><maker>Broken</maker><model>Bad</model><cropfactor>x</cropfactor></lens>
    </lensdatabase>"#;

    #[test]
    fn parses_every_element_and_skips_broken_entries() {
        let database = Database::parse(&[("sample.xml", SAMPLE), ("bad.xml", "<lens>")]);
        assert_eq!(database.mounts.len(), 1);
        assert_eq!(database.mounts[0].compat, ["M42"]);
        assert_eq!(database.cameras.len(), 1);
        assert_eq!(database.cameras[0].model.english(), "Alpha 7 IV");
        assert_eq!(database.lenses.len(), 1);
        assert_eq!(database.skipped.len(), 3, "{:?}", database.skipped);
        let lens = &database.lenses[0];
        assert_eq!(lens.aspect, 4.0 / 3.0);
        assert_eq!(
            lens.focal,
            Some(FocalRange {
                min: 70.0,
                max: 180.0
            })
        );
        assert_eq!(lens.aperture, Some(2.8));
        assert_eq!(
            lens.distortion[0].model,
            Distortion::Ptlens {
                a: 0.001,
                b: 0.0,
                c: 0.002
            }
        );
        assert_eq!(
            lens.distortion[1].model,
            Distortion::Poly5 {
                k1: -0.01,
                k2: 0.002
            }
        );
        assert_eq!(
            lens.tca[0].model,
            Tca::Linear {
                kr: 1.0002,
                kb: 0.9998
            }
        );
        assert_eq!(
            lens.tca[1].model,
            Tca::Poly3 {
                red: [1.0001, 0.0, -0.00001],
                blue: [0.9999, 0.00002, 0.0]
            }
        );
        assert_eq!(lens.vignetting[0].k, [-0.5, 0.1, -0.02]);
    }

    #[test]
    fn deeply_nested_file_parses_without_overflowing_the_stack() {
        let depth = 100_000;
        let text = format!(
            "<lensdatabase>{}{}</lensdatabase>",
            "<lens>".repeat(depth),
            "</lens>".repeat(depth)
        );
        let database = Database::parse(&[("deep.xml", &text)]);
        assert!(database.lenses.is_empty());
    }

    #[test]
    fn bundled_database_parses_without_skips() {
        let database = Database::bundled();
        assert!(database.skipped.is_empty(), "{:#?}", database.skipped);
        assert!(database.lenses.len() >= 1500, "{}", database.lenses.len());
        assert!(database.cameras.len() >= 1000, "{}", database.cameras.len());
        let unguessed: Vec<&str> = database
            .lenses
            .iter()
            .filter(|lens| lens.focal.is_none())
            .map(|lens| lens.model.primary.as_str())
            .collect();
        assert!(unguessed.is_empty(), "{unguessed:?}");
    }
}
