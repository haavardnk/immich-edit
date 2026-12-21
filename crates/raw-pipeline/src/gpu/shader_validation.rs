use naga::Module;
use naga::valid::{Capabilities, ValidationFlags, Validator};

use super::display_depth::DisplayDepth;
use super::passes::dcp_huesat::dcp_huesat_wgsl;
use super::passes::demosaic::{MARKESTEIJN_STAGES, RCD_STAGES, markesteijn_wgsl, rcd_wgsl};
use super::passes::effects_tone::effects_tone_wgsl;
use super::passes::lut::lut_wgsl;
use super::passes::meta_bins::{histogram_wgsl, scopes_wgsl};
use super::passes::mipgen::MIPGEN_WGSL;
use super::passes::retouch::{RETOUCH_PULL_WGSL, RETOUCH_PUSH_WGSL};

fn validate(src: &str) -> Result<Module, String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .map_err(|e| e.emit_to_string(src))?;
    Ok(module)
}

pub(super) fn parse(src: &str) -> Module {
    validate(src).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn every_pipeline_source_outside_the_layout_cases_validates() {
    let fixed = [
        ("mipgen.wgsl", MIPGEN_WGSL.to_owned()),
        ("retouch_push.wgsl", RETOUCH_PUSH_WGSL.to_owned()),
        ("retouch_pull.wgsl", RETOUCH_PULL_WGSL.to_owned()),
    ];
    let demosaic = RCD_STAGES
        .map(|(label, pass)| (label, rcd_wgsl(pass)))
        .into_iter()
        .chain(MARKESTEIJN_STAGES.map(|(label, pass)| (label, markesteijn_wgsl(pass))));
    let display = [DisplayDepth::Eight, DisplayDepth::Sixteen]
        .into_iter()
        .flat_map(|depth| {
            [
                ("effects_tone.wgsl", effects_tone_wgsl(depth)),
                ("lut.wgsl", lut_wgsl(depth)),
                ("histogram.wgsl", histogram_wgsl(depth)),
                ("scopes.wgsl", scopes_wgsl(depth)),
                ("dcp_huesat.wgsl", dcp_huesat_wgsl(depth.format())),
            ]
        });
    for (label, src) in fixed.into_iter().chain(demosaic).chain(display) {
        if let Err(e) = validate(&src) {
            panic!("{label}: {e}");
        }
    }
}
