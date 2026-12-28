mod flagged;
mod gain;
mod opcodes;

use super::mosaic::Mosaic;
use crate::geom::dng_warp::{DngWarp, EmbeddedLens};
use gain::{Gain, Gains, StagedGain};
use rawler::RawImage;
use rawler::dng::opcodes::{FixBadPixelsList, Opcode, OpcodeList, OpcodeStage};
#[cfg(fuzzing)]
use rawler::imgop::{Dim2, Point};

const STAGES: [OpcodeStage; 3] = [OpcodeStage::List1, OpcodeStage::List2, OpcodeStage::List3];
const MAX_OPCODES: usize = 1024;

#[derive(Debug, Default)]
pub(super) struct DngCorrections {
    bad_constant: Option<u32>,
    bad_lists: Vec<(OpcodeStage, FixBadPixelsList)>,
    gains: Gains,
    warp: Option<DngWarp>,
}

impl DngCorrections {
    pub(super) fn of(raw: &RawImage) -> Self {
        Self::from_lists(STAGES.map(|stage| raw.opcode_list(stage)))
    }

    fn from_lists(lists: [Option<&OpcodeList>; 3]) -> Self {
        let mut corrections = Self::default();
        STAGES
            .into_iter()
            .zip(lists)
            .filter_map(|(stage, list)| list.map(|list| (stage, list)))
            .flat_map(|(stage, list)| {
                list.opcodes()
                    .iter()
                    .take(MAX_OPCODES)
                    .map(move |op| (stage, op))
            })
            .for_each(|(stage, op)| corrections.add(stage, op));
        corrections
    }

    fn add(&mut self, stage: OpcodeStage, op: &Opcode) {
        let accepted = match (stage, op) {
            (OpcodeStage::List1, Opcode::FixBadPixelsConstant(fix)) => {
                self.bad_constant = Some(fix.constant);
                true
            }
            (OpcodeStage::List1 | OpcodeStage::List2, Opcode::FixBadPixelsList(bad)) => {
                self.bad_lists.push((stage, bad.clone()));
                true
            }
            (OpcodeStage::List2 | OpcodeStage::List3, Opcode::GainMap(map)) => {
                self.add_gain(stage, opcodes::gain_map(map).map(Gain::Map))
            }
            (OpcodeStage::List2 | OpcodeStage::List3, Opcode::FixVignetteRadial(radial)) => {
                self.add_gain(stage, opcodes::vignette(radial).map(Gain::Radial))
            }
            (OpcodeStage::List3, Opcode::WarpRectilinear(warp)) if self.warp.is_none() => {
                let warp = opcodes::warp(warp);
                let accepted = warp.is_some();
                self.warp = warp.filter(|warp| !warp.is_identity());
                accepted
            }
            _ => false,
        };
        if !accepted {
            tracing::info!(%stage, op = op.name(), optional = op.is_optional(), "skipping DNG opcode");
        }
    }

    fn add_gain(&mut self, stage: OpcodeStage, gain: Option<Gain>) -> bool {
        let accepted = gain.is_some();
        let after_warp = stage == OpcodeStage::List3 && self.warp.is_some();
        self.gains.extend(
            gain.filter(|gain| !gain.is_identity())
                .map(|gain| StagedGain {
                    stage,
                    after_warp,
                    gain,
                }),
        );
        accepted
    }

    pub(super) fn flagged_pixels(&self, raw: &RawImage) -> Vec<[usize; 2]> {
        flagged::flagged_pixels(self.bad_constant, &self.bad_lists, raw)
    }

    pub(super) fn has_gains(&self) -> bool {
        !self.gains.is_empty()
    }

    pub(super) fn apply_gains(&self, mosaic: &mut Mosaic) {
        self.gains.apply_mosaic(mosaic, self.warp.as_ref());
    }

    pub(super) fn apply_gains_rgb(&self, rgb: &mut [f32], width: usize, height: usize) {
        self.gains.apply_rgb(rgb, width, height, self.warp.as_ref());
    }

    pub(super) fn embedded_lens(&self, gains_applied: bool) -> EmbeddedLens {
        match (&self.warp, gains_applied && self.has_gains()) {
            (Some(warp), _) => EmbeddedLens::Warp(warp.clone()),
            (None, true) => EmbeddedLens::Shading,
            (None, false) => EmbeddedLens::Absent,
        }
    }
}

#[cfg(fuzzing)]
pub fn fuzz_opcodes(
    blobs: [Vec<u8>; 3],
    (width, height): (usize, usize),
) -> (Vec<f32>, Vec<[usize; 2]>) {
    let lists = blobs.map(|blob| OpcodeList::parse(&blob).ok());
    let corrections = DngCorrections::from_lists(lists.each_ref().map(Option::as_ref));
    let mut mosaic = vec![0.5; width * height];
    corrections.apply_gains(&mut Mosaic::new(&mut mosaic, width, height, "RGGB"));
    let mut rgb = vec![0.5; width * height * 3];
    corrections.apply_gains_rgb(&mut rgb, width, height);
    let warped = corrections.warp.iter().flat_map(|warp| {
        let frame = warp.frame(width, height);
        warp.planes.into_iter().flat_map(move |plane| {
            [[0.0, 0.0], [width as f32, height as f32]]
                .into_iter()
                .flat_map(move |[x, y]| frame.source_px(&plane, x, y))
        })
    });
    let values = mosaic.into_iter().chain(rgb).chain(warped).collect();
    let size = Dim2::new(width, height);
    let sites = corrections
        .bad_lists
        .iter()
        .flat_map(|(_, bad)| flagged::listed_sites(bad, Point::zero(), size))
        .collect();
    (values, sites)
}

#[cfg(test)]
mod tests;
