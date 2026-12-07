pub mod catalog;
pub mod denoise;
mod depth;
pub mod image;
mod instances;
pub mod model;
mod panoptic;
pub mod refine;
pub mod runtime;
pub mod sam;
pub mod sam3;
pub mod segmenter;

pub use catalog::{CATALOG, CatalogEntry, CatalogFile, Cost, Tier};
pub use denoise::Denoiser;
pub use depth::refine_depth;
pub use instances::{Instances, PlaneBox, UnitBox, union};
pub use model::{
    Activation, Fit, LabelSet, Layout, ModelInput, ModelKind, ModelSpec, Normalization,
};
pub use refine::{BakeParams, RangeWindow, bake};
pub use runtime::{Backend, ModelError, ModelRuntime, RuntimeMode, SessionConfig};
pub use sam::{BoxPrompt, ClickPoint, Embedding, EmbeddingTensor, SamDecoder, SamEncoder};
pub use sam3::{
    CropBox, Phrase, PhraseTable, SAM3_INSTANCE_GATE, Sam3Decoder, Sam3Encoder, Sam3Maps,
};
pub use segmenter::{Mask, Segmenter};
