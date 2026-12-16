const SIGNATURE: &[u8] = b"MPF\0";
const BIG_ENDIAN: [u8; 4] = [b'M', b'M', 0x00, 0x2A];
const FIRST_IFD: u32 = 8;
const TAG_VERSION: u16 = 0xB000;
const TAG_NUMBER_OF_IMAGES: u16 = 0xB001;
const TAG_ENTRIES: u16 = 0xB002;
const TYPE_LONG: u16 = 4;
const TYPE_UNDEFINED: u16 = 7;
const IMAGES: u32 = 2;
const ENTRY_BYTES: u32 = 16;
const TAGS: u16 = 3;
const PRIMARY_IMAGE: u32 = 0x0003_0000;
const UNDEFINED_IMAGE: u32 = 0;

pub(super) const HEADER_OFFSET: usize = 4 + SIGNATURE.len();

pub(super) fn index(primary_len: u32, gain_map_len: u32, header_at: u32) -> Vec<u8> {
    let entries_at = FIRST_IFD + 2 + 12 * TAGS as u32 + 4;
    let mut out =
        Vec::with_capacity(SIGNATURE.len() + (entries_at + IMAGES * ENTRY_BYTES) as usize);
    out.extend_from_slice(SIGNATURE);
    out.extend_from_slice(&BIG_ENDIAN);
    out.extend_from_slice(&FIRST_IFD.to_be_bytes());
    out.extend_from_slice(&TAGS.to_be_bytes());
    tag(
        &mut out,
        TAG_VERSION,
        TYPE_UNDEFINED,
        4,
        u32::from_be_bytes(*b"0100"),
    );
    tag(&mut out, TAG_NUMBER_OF_IMAGES, TYPE_LONG, 1, IMAGES);
    tag(
        &mut out,
        TAG_ENTRIES,
        TYPE_UNDEFINED,
        IMAGES * ENTRY_BYTES,
        entries_at,
    );
    out.extend_from_slice(&0u32.to_be_bytes());
    entry(&mut out, PRIMARY_IMAGE, primary_len, 0);
    entry(
        &mut out,
        UNDEFINED_IMAGE,
        gain_map_len,
        primary_len - header_at,
    );
    out
}

fn tag(out: &mut Vec<u8>, id: u16, kind: u16, count: u32, value: u32) {
    out.extend_from_slice(&id.to_be_bytes());
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&value.to_be_bytes());
}

fn entry(out: &mut Vec<u8>, attribute: u32, size: u32, offset: u32) {
    out.extend_from_slice(&attribute.to_be_bytes());
    out.extend_from_slice(&size.to_be_bytes());
    out.extend_from_slice(&offset.to_be_bytes());
    out.extend_from_slice(&[0; 4]);
}
