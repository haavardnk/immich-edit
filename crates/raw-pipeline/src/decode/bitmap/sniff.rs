#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::decode) enum InputFormat {
    Jpeg,
    Png,
    Tiff,
    Webp,
    Heif,
    Jxl,
    Gif,
    Bmp,
}

pub(in crate::decode) fn is_video_container(data: &[u8]) -> bool {
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        return matches!(
            &data[8..12],
            b"isom"
                | b"iso2"
                | b"iso3"
                | b"iso4"
                | b"iso5"
                | b"iso6"
                | b"mp41"
                | b"mp42"
                | b"M4V "
                | b"M4VH"
                | b"M4VP"
                | b"qt  "
                | b"3gp4"
                | b"3gp5"
                | b"3gp6"
                | b"3gp7"
                | b"3gp8"
                | b"3gp9"
                | b"3g2a"
                | b"3g2b"
                | b"3g2c"
                | b"avc1"
                | b"mmp4"
                | b"MSNV"
                | b"f4v "
        );
    }
    if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return true;
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"AVI " {
        return true;
    }
    if data.len() >= 4 && &data[0..4] == b"FLV\x01" {
        return true;
    }
    if data.starts_with(&[0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11]) {
        return true;
    }
    if data.len() >= 4 && &data[0..4] == b"OggS" {
        return true;
    }
    data.starts_with(&[0x00, 0x00, 0x01, 0xBA])
}

pub(in crate::decode) fn sniff_format(data: &[u8]) -> Option<InputFormat> {
    if data.len() >= 3 && data[0] == 0xFF && data[1] == 0xD8 && data[2] == 0xFF {
        return Some(InputFormat::Jpeg);
    }
    if data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(InputFormat::Png);
    }
    if data.len() >= 4 && (&data[0..4] == b"II*\0" || &data[0..4] == b"MM\0*") {
        return Some(InputFormat::Tiff);
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some(InputFormat::Webp);
    }
    if data.len() >= 12 && &data[4..8] == b"ftyp" {
        let brand = &data[8..12];
        if matches!(
            brand,
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"avif" | b"avis"
        ) {
            return Some(InputFormat::Heif);
        }
    }
    if data.len() >= 2 && data[0] == 0xFF && data[1] == 0x0A {
        return Some(InputFormat::Jxl);
    }
    if data.len() >= 12 && &data[0..12] == b"\0\0\0\x0CJXL \r\n\x87\n" {
        return Some(InputFormat::Jxl);
    }
    if data.len() >= 6 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
        return Some(InputFormat::Gif);
    }
    if data.len() >= 2 && &data[0..2] == b"BM" {
        return Some(InputFormat::Bmp);
    }
    None
}
