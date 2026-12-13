use std::sync::OnceLock;

use libheif_rs::LibHeif;

pub(crate) fn libheif() -> &'static LibHeif {
    static LIB: OnceLock<LibHeif> = OnceLock::new();
    LIB.get_or_init(LibHeif::new)
}
