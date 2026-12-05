#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKind {
    Subject,
    People,
    Sky,
    Depth,
    Semantic,
    Click,
    Denoise,
}

impl ModelKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Subject => "subject",
            Self::People => "people",
            Self::Sky => "sky",
            Self::Depth => "depth",
            Self::Semantic => "semantic",
            Self::Click => "click",
            Self::Denoise => "denoise",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelSet {
    Ade20k,
    CocoPanoptic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    Dense,
    Panoptic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Nchw,
    Nhwc,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Normalization {
    pub scale: f32,
    pub mean: [f32; 3],
    pub std: [f32; 3],
}

impl Normalization {
    pub const IMAGENET: Self = Self {
        scale: 1.0 / 255.0,
        mean: [0.485, 0.456, 0.406],
        std: [0.229, 0.224, 0.225],
    };
    pub const SIGNED: Self = Self {
        scale: 1.0 / 255.0,
        mean: [0.5, 0.5, 0.5],
        std: [0.5, 0.5, 0.5],
    };
    pub const HALF_MEAN: Self = Self {
        scale: 1.0 / 255.0,
        mean: [0.5, 0.5, 0.5],
        std: [1.0, 1.0, 1.0],
    };
    pub const UNIT: Self = Self {
        scale: 1.0 / 255.0,
        mean: [0.0, 0.0, 0.0],
        std: [1.0, 1.0, 1.0],
    };
    pub const MMSEG: Self = Self {
        scale: 1.0,
        mean: [123.675, 116.28, 103.53],
        std: [58.395, 57.12, 57.375],
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Stretch,
    Contain,
    ContainTopLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    Sigmoid,
    MinMax,
    Classes { ids: &'static [usize] },
    None,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelSpec {
    pub kind: ModelKind,
    pub input_edge: u32,
    pub layout: Layout,
    pub fit: Fit,
    pub normalization: Normalization,
    pub activation: Activation,
    pub labels: Option<LabelSet>,
    pub head: Head,
}

impl ModelSpec {
    pub const U2NET: Self = Self {
        kind: ModelKind::Subject,
        input_edge: 320,
        layout: Layout::Nchw,
        fit: Fit::Contain,
        normalization: Normalization::IMAGENET,
        activation: Activation::MinMax,
        labels: None,
        head: Head::Dense,
    };
    pub const ORMBG: Self = Self {
        kind: ModelKind::Subject,
        input_edge: 1024,
        layout: Layout::Nchw,
        fit: Fit::Stretch,
        normalization: Normalization::UNIT,
        activation: Activation::MinMax,
        labels: None,
        head: Head::Dense,
    };
    pub const BIREFNET: Self = Self {
        kind: ModelKind::Subject,
        input_edge: 1024,
        layout: Layout::Nchw,
        fit: Fit::Stretch,
        normalization: Normalization::IMAGENET,
        activation: Activation::Sigmoid,
        labels: None,
        head: Head::Dense,
    };
    pub const MODNET: Self = Self {
        kind: ModelKind::People,
        input_edge: 512,
        layout: Layout::Nchw,
        fit: Fit::Contain,
        normalization: Normalization::SIGNED,
        activation: Activation::None,
        labels: None,
        head: Head::Dense,
    };
    pub const SKYSEG: Self = Self {
        kind: ModelKind::Sky,
        input_edge: 320,
        layout: Layout::Nchw,
        fit: Fit::Contain,
        normalization: Normalization::IMAGENET,
        activation: Activation::MinMax,
        labels: None,
        head: Head::Dense,
    };
    pub const DEPTH_ANYTHING: Self = Self {
        kind: ModelKind::Depth,
        input_edge: 518,
        layout: Layout::Nchw,
        fit: Fit::Contain,
        normalization: Normalization::IMAGENET,
        activation: Activation::MinMax,
        labels: None,
        head: Head::Dense,
    };
    pub const SAM: Self = Self {
        kind: ModelKind::Click,
        input_edge: 1024,
        layout: Layout::Nchw,
        fit: Fit::ContainTopLeft,
        normalization: Normalization::MMSEG,
        activation: Activation::Sigmoid,
        labels: None,
        head: Head::Dense,
    };
    pub const SEGFORMER_ADE: Self = Self {
        kind: ModelKind::Semantic,
        input_edge: 512,
        layout: Layout::Nchw,
        fit: Fit::Stretch,
        normalization: Normalization::IMAGENET,
        activation: Activation::Classes { ids: &[0] },
        labels: Some(LabelSet::Ade20k),
        head: Head::Dense,
    };
    pub const EOMT: Self = Self {
        kind: ModelKind::Semantic,
        input_edge: 640,
        layout: Layout::Nchw,
        fit: Fit::ContainTopLeft,
        normalization: Normalization::IMAGENET,
        activation: Activation::Classes { ids: &[] },
        labels: Some(LabelSet::CocoPanoptic),
        head: Head::Panoptic,
    };
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelInput {
    Image(ModelSpec),
    Tile { edge: u32 },
}

impl ModelInput {
    pub const NIND_DENOISE: Self = Self::Tile { edge: 504 };

    pub fn edge(&self) -> u32 {
        match self {
            Self::Image(spec) => spec.input_edge,
            Self::Tile { edge } => *edge,
        }
    }

    pub fn image(&self) -> Option<&ModelSpec> {
        match self {
            Self::Image(spec) => Some(spec),
            Self::Tile { .. } => None,
        }
    }
}
