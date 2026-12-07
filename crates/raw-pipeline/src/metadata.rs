mod corrections;
pub mod exif;
mod shot;
mod source;

use little_exif::metadata::Metadata;

pub use corrections::{Corrections, Description, Location, Taken, WallTime};
pub use shot::Shot;
pub use source::read;

#[derive(Debug, Clone)]
pub struct ExportMetadata {
    pub exif: Option<Metadata>,
    pub location: bool,
    pub corrections: Corrections,
}
