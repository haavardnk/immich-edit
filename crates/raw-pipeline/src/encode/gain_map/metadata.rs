use crate::hdr::GainPlane;

const ISO_URN: &[u8] = b"urn:iso:std:iso:ts:21496:-1\0";
const ISO_VERSIONS: [u8; 4] = [0, 0, 0, 0];
const ISO_USE_BASE_COLOUR_SPACE: u8 = 0x40;
const DENOMINATOR: u32 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GainMapMetadata {
    pub min_log2: f32,
    pub max_log2: f32,
}

pub(super) fn primary_iso() -> Vec<u8> {
    [ISO_URN, &ISO_VERSIONS].concat()
}

fn rational(value: f32) -> [u8; 8] {
    let numerator = (value * DENOMINATOR as f32).round() as i32;
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&numerator.to_be_bytes());
    out[4..].copy_from_slice(&DENOMINATOR.to_be_bytes());
    out
}

impl GainMapMetadata {
    pub fn for_plane(plane: &GainPlane) -> Self {
        let lowest = plane.log2.iter().map(|v| v.to_f32()).fold(0.0, f32::min);
        Self {
            min_log2: lowest.max(-plane.headroom_stops),
            max_log2: plane.headroom_stops,
        }
    }

    pub fn quantize(&self, plane: &GainPlane) -> Vec<u8> {
        plane
            .log2
            .iter()
            .map(|v| ((v.to_f32() - self.min_log2) / self.span()).clamp(0.0, 1.0))
            .map(|recovery| (recovery * 255.0).round() as u8)
            .collect()
    }

    pub fn gain_map_iso(&self) -> Vec<u8> {
        let mut out = primary_iso();
        out.push(ISO_USE_BASE_COLOUR_SPACE);
        let fields = [
            0.0,
            self.max_log2,
            self.min_log2,
            self.max_log2,
            1.0,
            0.0,
            0.0,
        ];
        fields
            .iter()
            .for_each(|v| out.extend_from_slice(&rational(*v)));
        out
    }

    fn span(&self) -> f32 {
        (self.max_log2 - self.min_log2).max(f32::MIN_POSITIVE)
    }

    pub fn gain_map_xmp(&self) -> String {
        let (min, max) = (self.min_log2, self.max_log2);
        format!(
            concat!(
                r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">"#,
                r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">"#,
                r#"<rdf:Description rdf:about="" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/""#,
                r#" hdrgm:Version="1.0" hdrgm:GainMapMin="{min}" hdrgm:GainMapMax="{max}""#,
                r#" hdrgm:Gamma="1" hdrgm:OffsetSDR="0" hdrgm:OffsetHDR="0""#,
                r#" hdrgm:HDRCapacityMin="0" hdrgm:HDRCapacityMax="{max}""#,
                r#" hdrgm:BaseRenditionIsHDR="False"/>"#,
                r#"</rdf:RDF></x:xmpmeta>"#,
            ),
            min = min,
            max = max,
        )
    }

    pub fn primary_xmp(&self, gain_map_len: usize) -> String {
        format!(
            concat!(
                r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">"#,
                r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">"#,
                r#"<rdf:Description rdf:about="""#,
                r#" xmlns:Container="http://ns.google.com/photos/1.0/container/""#,
                r#" xmlns:Item="http://ns.google.com/photos/1.0/container/item/""#,
                r#" xmlns:hdrgm="http://ns.adobe.com/hdr-gain-map/1.0/" hdrgm:Version="1.0">"#,
                r#"<Container:Directory><rdf:Seq>"#,
                r#"<rdf:li rdf:parseType="Resource">"#,
                r#"<Container:Item Item:Semantic="Primary" Item:Mime="image/jpeg"/></rdf:li>"#,
                r#"<rdf:li rdf:parseType="Resource">"#,
                r#"<Container:Item Item:Semantic="GainMap" Item:Mime="image/jpeg" Item:Length="{len}"/>"#,
                r#"</rdf:li></rdf:Seq></Container:Directory>"#,
                r#"</rdf:Description></rdf:RDF></x:xmpmeta>"#,
            ),
            len = gain_map_len,
        )
    }
}
