use super::{GpuRoute, Op, Stage};
use crate::edits::{Edits, HdrEdits};

pub struct HdrOp;

impl Op for HdrOp {
    fn id(&self) -> &'static str {
        "hdr"
    }
    fn gpu_route(&self) -> GpuRoute {
        GpuRoute::Manifest
    }
    fn stage(&self) -> Stage {
        Stage::Output
    }
    fn order(&self) -> i32 {
        100
    }
    fn is_active(&self, _edits: &Edits) -> bool {
        false
    }
    fn to_doc(&self, edits: &Edits) -> Option<serde_json::Value> {
        if edits.hdr.is_default() {
            return None;
        }
        serde_json::to_value(edits.hdr).ok()
    }
    fn apply_doc(&self, value: &serde_json::Value, edits: &mut Edits) {
        if let Ok(hdr) = serde_json::from_value::<HdrEdits>(value.clone()) {
            edits.hdr = hdr;
        }
    }
}
