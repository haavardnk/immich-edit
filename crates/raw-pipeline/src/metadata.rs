mod corrections;
pub mod exif;
mod shot;
mod source;
pub(crate) mod tags;

pub use corrections::{Corrections, Credit, Description, Location, Taken, WallTime};
pub use shot::Shot;
pub use source::read;
pub use tags::Tags;

#[derive(Debug, Clone)]
pub struct ExportMetadata {
    pub exif: Option<Tags>,
    pub location: bool,
    pub corrections: Corrections,
}
