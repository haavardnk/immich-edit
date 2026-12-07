use std::collections::HashSet;

use kamadak_exif::{Context, In, Tag};

use super::MAX_TAG_BYTES;

const HEADER: usize = 8;
const ENTRY: usize = 12;
const MAX_CHAIN: u16 = 8;
pub(super) const MAX_ENTRIES: usize = 1 << 16;
pub(super) const MAX_READ_BYTES: usize = 16 << 20;
pub(super) const SEGMENT_BYTES: usize = size_of::<Vec<u8>>();
const ASCII: u16 = 2;
const LONG: u16 = 4;
const UNREADABLE: u16 = 0;
const POINTERS: [(Context, u16, Context); 3] = [
    (Context::Tiff, 0x8769, Context::Exif),
    (Context::Tiff, 0x8825, Context::Gps),
    (Context::Exif, 0xa005, Context::Interop),
];

pub(super) struct Layout {
    pub(super) tiff: Vec<u8>,
    pub(super) readable: Vec<(Tag, In)>,
}

struct Over;

struct Walk {
    bytes: Vec<u8>,
    little: bool,
    seen: HashSet<usize>,
    entries: usize,
    budget: usize,
    readable: Vec<(Tag, In)>,
}

pub(super) fn scan(tiff: &[u8]) -> Option<Layout> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let mut walk = Walk {
        bytes: tiff.to_vec(),
        little,
        seen: HashSet::new(),
        entries: 0,
        budget: MAX_READ_BYTES,
        readable: Vec::new(),
    };
    let mut next = walk.u32_at(4)? as usize;
    for ifd in 0..MAX_CHAIN {
        if next == 0 {
            break;
        }
        match walk.ifd(next, Context::Tiff, ifd).ok()? {
            Some(offset) => next = offset,
            None => break,
        }
    }
    Some(Layout {
        tiff: walk.bytes,
        readable: walk.readable,
    })
}

fn unit_bytes(kind: u16) -> usize {
    match kind {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 => 4,
        5 | 10 | 12 => 8,
        _ => 0,
    }
}

impl Walk {
    fn ifd(&mut self, offset: usize, context: Context, ifd: u16) -> Result<Option<usize>, Over> {
        let Some(count) = self.u16_at(offset) else {
            return Ok(None);
        };
        if !self.seen.insert(offset) {
            return Ok(None);
        }
        for index in 0..usize::from(count) {
            let entry = offset + 2 + ENTRY * index;
            if self.bytes.len() < entry + ENTRY {
                return Ok(None);
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return Err(Over);
            }
            self.entry(entry, context, ifd)?;
        }
        Ok(self
            .u32_at(offset + 2 + ENTRY * usize::from(count))
            .map(|next| next as usize))
    }

    fn entry(&mut self, entry: usize, context: Context, ifd: u16) -> Result<(), Over> {
        let (Some(id), Some(kind), Some(count)) = (
            self.u16_at(entry),
            self.u16_at(entry + 2),
            self.u32_at(entry + 4),
        ) else {
            return Ok(());
        };
        let child = POINTERS
            .iter()
            .find(|(parent, pointer, _)| *parent == context && *pointer == id);
        if let Some(&(_, _, child)) = child {
            if let Some(target) = self.pointer(entry, kind) {
                self.ifd(target, child, ifd)?;
            }
            return Ok(());
        }
        let unit = unit_bytes(kind);
        let Some(len) = unit.checked_mul(count as usize) else {
            return Ok(());
        };
        let stored = len <= 4
            || self
                .u32_at(entry + 8)
                .and_then(|at| (at as usize).checked_add(len))
                .is_some_and(|end| end <= self.bytes.len());
        if unit == 0 || len > MAX_TAG_BYTES || !stored {
            return Ok(());
        }
        let cost = if kind == ASCII {
            len * (1 + SEGMENT_BYTES)
        } else {
            len
        };
        if cost > self.budget {
            self.budget = 0;
            return Ok(());
        }
        self.budget -= cost;
        self.readable.push((Tag(context, id), In(ifd)));
        Ok(())
    }

    fn pointer(&mut self, entry: usize, kind: u16) -> Option<usize> {
        let target = match kind {
            1 => self.bytes.get(entry + 8).map(|&b| usize::from(b)),
            3 => self.u16_at(entry + 8).map(usize::from),
            4 | 13 => self.u32_at(entry + 8).map(|v| v as usize),
            _ => None,
        }
        .filter(|&target| target >= HEADER && target < self.bytes.len());
        match target {
            Some(target) => {
                self.set_u16(entry + 2, LONG);
                self.set_u32(entry + 4, 1);
                self.set_u32(entry + 8, target as u32);
            }
            None => self.set_u16(entry + 2, UNREADABLE),
        }
        target
    }

    fn u16_at(&self, at: usize) -> Option<u16> {
        let bytes: [u8; 2] = self.bytes.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.little {
            u16::from_le_bytes(bytes)
        } else {
            u16::from_be_bytes(bytes)
        })
    }

    fn u32_at(&self, at: usize) -> Option<u32> {
        let bytes: [u8; 4] = self.bytes.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.little {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    }

    fn set_u16(&mut self, at: usize, value: u16) {
        let bytes = if self.little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        self.bytes[at..at + 2].copy_from_slice(&bytes);
    }

    fn set_u32(&mut self, at: usize, value: u32) {
        let bytes = if self.little {
            value.to_le_bytes()
        } else {
            value.to_be_bytes()
        };
        self.bytes[at..at + 4].copy_from_slice(&bytes);
    }
}
