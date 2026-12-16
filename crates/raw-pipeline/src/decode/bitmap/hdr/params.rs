const MULTICHANNEL: u8 = 0x80;
const COMMON_DENOMINATOR: u8 = 0x08;
const BACKWARD_DIRECTION: u8 = 0x04;
const HDRGM_NS: &str = "http://ns.adobe.com/hdr-gain-map/1.0/";
const RDF_NS: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const DEFAULT_OFFSET: f32 = 1.0 / 64.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::decode) struct GainMapParams {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub gamma: [f32; 3],
    pub offset_sdr: [f32; 3],
    pub offset_hdr: [f32; 3],
    pub capacity_min: f32,
    pub capacity_max: f32,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let chunk = self.bytes.get(self.at..self.at + N)?.try_into().ok()?;
        self.at += N;
        Some(chunk)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_be_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_be_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_be_bytes)
    }
}

fn ratio(numerator: f64, denominator: u32) -> Option<f32> {
    (denominator != 0).then(|| (numerator / f64::from(denominator)) as f32)
}

struct Channel {
    min: f32,
    max: f32,
    gamma: f32,
    offset_sdr: f32,
    offset_hdr: f32,
}

impl GainMapParams {
    pub fn from_iso(bytes: &[u8]) -> Option<Self> {
        let mut c = Cursor { bytes, at: 0 };
        let minimum_version = c.u16()?;
        let _writer_version = c.u16()?;
        if minimum_version != 0 {
            return None;
        }
        let flags = c.u8()?;
        if flags & BACKWARD_DIRECTION != 0 {
            return None;
        }
        let channels = if flags & MULTICHANNEL != 0 { 3 } else { 1 };
        let (base, alternate, read): (f32, f32, Vec<Channel>) = if flags & COMMON_DENOMINATOR != 0 {
            let d = c.u32()?;
            let base = ratio(f64::from(c.u32()?), d)?;
            let alternate = ratio(f64::from(c.u32()?), d)?;
            let read = (0..channels)
                .map(|_| {
                    Some(Channel {
                        min: ratio(f64::from(c.i32()?), d)?,
                        max: ratio(f64::from(c.i32()?), d)?,
                        gamma: ratio(f64::from(c.u32()?), d)?,
                        offset_sdr: ratio(f64::from(c.i32()?), d)?,
                        offset_hdr: ratio(f64::from(c.i32()?), d)?,
                    })
                })
                .collect::<Option<_>>()?;
            (base, alternate, read)
        } else {
            let mut unsigned = || ratio(f64::from(c.u32()?), c.u32()?);
            let base = unsigned()?;
            let alternate = unsigned()?;
            let read = (0..channels)
                .map(|_| {
                    let mut signed = || ratio(f64::from(c.i32()?), c.u32()?);
                    let min = signed()?;
                    let max = signed()?;
                    let gamma = ratio(f64::from(c.u32()?), c.u32()?)?;
                    let offset_sdr = ratio(f64::from(c.i32()?), c.u32()?)?;
                    let offset_hdr = ratio(f64::from(c.i32()?), c.u32()?)?;
                    Some(Channel {
                        min,
                        max,
                        gamma,
                        offset_sdr,
                        offset_hdr,
                    })
                })
                .collect::<Option<_>>()?;
            (base, alternate, read)
        };
        Self::assemble(&read, base, alternate)
    }

    pub fn from_xmp(xmp: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(xmp).ok()?;
        let doc = roxmltree::Document::parse(text.trim_end_matches('\0')).ok()?;
        let read = |name: &str, default: Option<f32>| -> Option<[f32; 3]> {
            match values(&doc, name).as_slice() {
                [v] => Some([*v; 3]),
                [r, g, b] => Some([*r, *g, *b]),
                [] => default.map(|d| [d; 3]),
                _ => None,
            }
        };
        if values_text(&doc, "BaseRenditionIsHDR").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
            return None;
        }
        let max = read("GainMapMax", None)?;
        let min = read("GainMapMin", Some(0.0))?;
        let gamma = read("Gamma", Some(1.0))?;
        let offset_sdr = read("OffsetSDR", Some(DEFAULT_OFFSET))?;
        let offset_hdr = read("OffsetHDR", Some(DEFAULT_OFFSET))?;
        let capacity_min = read("HDRCapacityMin", Some(0.0))?[0];
        let capacity_max = read("HDRCapacityMax", None)?[0];
        let read: Vec<Channel> = (0..3)
            .map(|i| Channel {
                min: min[i],
                max: max[i],
                gamma: gamma[i],
                offset_sdr: offset_sdr[i],
                offset_hdr: offset_hdr[i],
            })
            .collect();
        Self::assemble(&read, capacity_min, capacity_max)
    }

    fn assemble(read: &[Channel], capacity_min: f32, capacity_max: f32) -> Option<Self> {
        let channel = |i: usize| read.get(i).or_else(|| read.first());
        let pick = |f: fn(&Channel) -> f32| -> Option<[f32; 3]> {
            Some([f(channel(0)?), f(channel(1)?), f(channel(2)?)])
        };
        let params = Self {
            min: pick(|c| c.min)?,
            max: pick(|c| c.max)?,
            gamma: pick(|c| c.gamma)?,
            offset_sdr: pick(|c| c.offset_sdr)?,
            offset_hdr: pick(|c| c.offset_hdr)?,
            capacity_min,
            capacity_max,
        };
        params.is_valid().then_some(params)
    }

    fn is_valid(&self) -> bool {
        let finite = [self.capacity_min, self.capacity_max]
            .iter()
            .chain(&self.min)
            .chain(&self.max)
            .chain(&self.gamma)
            .chain(&self.offset_sdr)
            .chain(&self.offset_hdr)
            .all(|v| v.is_finite());
        finite
            && self.capacity_max > self.capacity_min
            && self.capacity_min >= 0.0
            && self.gamma.iter().all(|g| *g > 0.0)
            && (0..3).all(|i| self.max[i] >= self.min[i])
    }

    pub fn headroom_stops(&self) -> f32 {
        self.capacity_max
    }
}

fn hdrgm_nodes<'a, 'input>(
    doc: &'a roxmltree::Document<'input>,
    name: &'a str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'input>> + 'a {
    doc.descendants().filter(move |n| {
        n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(HDRGM_NS)
    })
}

fn values_text<'a>(doc: &'a roxmltree::Document, name: &'a str) -> Option<&'a str> {
    doc.descendants()
        .find_map(|n| n.attribute((HDRGM_NS, name)))
        .or_else(|| hdrgm_nodes(doc, name).find_map(|n| n.text()))
}

fn values(doc: &roxmltree::Document, name: &str) -> Vec<f32> {
    if let Some(attr) = doc
        .descendants()
        .find_map(|n| n.attribute((HDRGM_NS, name)))
    {
        return attr.trim().parse().into_iter().collect();
    }
    let Some(node) = hdrgm_nodes(doc, name).next() else {
        return Vec::new();
    };
    let items: Vec<f32> = node
        .descendants()
        .filter(|n| n.tag_name().name() == "li" && n.tag_name().namespace() == Some(RDF_NS))
        .filter_map(|n| n.text()?.trim().parse().ok())
        .collect();
    if !items.is_empty() {
        return items;
    }
    node.text()
        .and_then(|t| t.trim().parse().ok())
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests;
