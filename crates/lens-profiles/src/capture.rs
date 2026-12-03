use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Default)]
pub struct Capture {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub raw_lens: Option<String>,
    pub focal: Option<f32>,
    pub focal_35: Option<f32>,
    pub aperture: Option<f32>,
    pub distance: Option<f32>,
}

type CaptureKey<'a> = ([Option<&'a str>; 4], [Option<u32>; 4]);

impl Capture {
    fn key(&self) -> CaptureKey<'_> {
        let bits = |value: Option<f32>| value.map(f32::to_bits);
        (
            [
                self.make.as_deref(),
                self.model.as_deref(),
                self.lens.as_deref(),
                self.raw_lens.as_deref(),
            ],
            [
                bits(self.focal),
                bits(self.focal_35),
                bits(self.aperture),
                bits(self.distance),
            ],
        )
    }
}

impl PartialEq for Capture {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for Capture {}

impl Hash for Capture {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key().hash(state);
    }
}
