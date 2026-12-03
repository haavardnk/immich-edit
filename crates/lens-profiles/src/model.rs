use crate::names::{maker_key, words};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Localized {
    pub primary: String,
    pub translations: Vec<(String, String)>,
}

impl Localized {
    pub fn new(primary: impl Into<String>) -> Self {
        Self {
            primary: primary.into(),
            translations: Vec::new(),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &str> + Clone {
        std::iter::once(self.primary.as_str())
            .chain(self.translations.iter().map(|(_, text)| text.as_str()))
    }

    pub fn english(&self) -> &str {
        self.translations
            .iter()
            .find(|(lang, _)| lang == "en")
            .map_or(self.primary.as_str(), |(_, text)| text.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mount {
    pub name: String,
    pub compat: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    pub maker: Localized,
    pub model: Localized,
    pub mount: String,
    pub crop: f32,
}

impl Camera {
    pub fn fixed_lens(&self) -> bool {
        fixed_mount(&self.mount)
    }
}

pub(crate) fn fixed_mount(mount: &str) -> bool {
    mount.starts_with(char::is_lowercase)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocalRange {
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Distortion {
    Poly3 { k1: f32 },
    Poly5 { k1: f32, k2: f32 },
    Ptlens { a: f32, b: f32, c: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tca {
    Linear { kr: f32, kb: f32 },
    Poly3 { red: [f32; 3], blue: [f32; 3] },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calibration<M> {
    pub focal: f32,
    pub model: M,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vignetting {
    pub focal: f32,
    pub aperture: f32,
    pub distance: f32,
    pub k: [f32; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lens {
    pub maker: Localized,
    pub model: Localized,
    pub mounts: Vec<String>,
    pub focal: Option<FocalRange>,
    pub aperture: Option<f32>,
    pub crop: f32,
    pub aspect: f32,
    pub distortion: Vec<Calibration<Distortion>>,
    pub tca: Vec<Calibration<Tca>>,
    pub vignetting: Vec<Vignetting>,
}

impl Lens {
    pub fn built_in(&self) -> bool {
        !self.mounts.is_empty() && self.mounts.iter().all(|mount| fixed_mount(mount))
    }

    pub fn display_name(&self) -> String {
        let name = self.model.english();
        let maker = self.maker.english();
        let named = words(name).first().is_some_and(|first| {
            self.maker
                .all()
                .any(|maker| maker_key(maker).contains(first))
        });
        if named || maker.is_empty() {
            name.to_string()
        } else {
            format!("{maker} {name}")
        }
    }
}
