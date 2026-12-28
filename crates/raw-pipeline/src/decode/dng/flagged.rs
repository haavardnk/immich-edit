use crate::decode::mosaic::active_area;
use rawler::RawImage;
use rawler::dng::opcodes::{FixBadPixelsList, OpcodeStage};
use rawler::imgop::{Dim2, Point, Rect};
use rawler::rawimage::RawImageData;

const MAX_FLAGGED: usize = 1 << 20;

pub(super) fn flagged_pixels(
    constant: Option<u32>,
    lists: &[(OpcodeStage, FixBadPixelsList)],
    raw: &RawImage,
) -> Vec<[usize; 2]> {
    let area = active_area(raw);
    let constant = constant
        .map(|value| constant_sites(value, raw, area))
        .unwrap_or_default();
    let listed = lists.iter().flat_map(|(stage, bad)| {
        let origin = match stage {
            OpcodeStage::List1 => area.p,
            OpcodeStage::List2 | OpcodeStage::List3 => Point::zero(),
        };
        listed_sites(bad, origin, area.d)
    });
    let mut flagged: Vec<[usize; 2]> = constant
        .into_iter()
        .chain(listed)
        .take(MAX_FLAGGED + 1)
        .collect();
    if flagged.len() > MAX_FLAGGED {
        tracing::warn!("truncating DNG bad pixel list at {MAX_FLAGGED} sites");
        flagged.truncate(MAX_FLAGGED);
    }
    flagged
}

pub(super) fn listed_sites(
    bad: &FixBadPixelsList,
    origin: Point,
    size: Dim2,
) -> impl Iterator<Item = [usize; 2]> + '_ {
    let points = bad
        .points
        .iter()
        .filter_map(move |&(row, col)| local([col, row], origin, size));
    let rects = bad
        .rects
        .iter()
        .flat_map(move |&rect| clip(rect, origin, size));
    points.chain(rects)
}

fn local([x, y]: [i32; 2], origin: Point, size: Dim2) -> Option<[usize; 2]> {
    let x = usize::try_from(x).ok()?.checked_sub(origin.x)?;
    let y = usize::try_from(y).ok()?.checked_sub(origin.y)?;
    (x < size.w && y < size.h).then_some([x, y])
}

fn clip(
    (top, left, bottom, right): (i32, i32, i32, i32),
    origin: Point,
    size: Dim2,
) -> impl Iterator<Item = [usize; 2]> {
    let span = |lo: i32, hi: i32, origin: usize, len: usize| {
        let lo = (lo.max(0) as usize).saturating_sub(origin);
        let hi = (hi.max(0) as usize).saturating_sub(origin).min(len);
        lo..hi.max(lo)
    };
    let rows = span(top, bottom, origin.y, size.h);
    let cols = span(left, right, origin.x, size.w);
    rows.flat_map(move |y| cols.clone().map(move |x| [x, y]))
}

fn constant_sites(value: u32, raw: &RawImage, area: Rect) -> Vec<[usize; 2]> {
    let RawImageData::Integer(src) = &raw.data else {
        return Vec::new();
    };
    if raw.cpp != 1 {
        return Vec::new();
    }
    src.chunks_exact(raw.width.max(1))
        .skip(area.p.y)
        .take(area.d.h)
        .enumerate()
        .flat_map(|(y, row)| {
            row.iter()
                .skip(area.p.x)
                .take(area.d.w)
                .enumerate()
                .filter(move |(_, v)| u32::from(**v) == value)
                .map(move |(x, _)| [x, y])
        })
        .take(MAX_FLAGGED + 1)
        .collect()
}
