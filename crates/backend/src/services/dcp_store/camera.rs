pub(super) fn normalize_model(s: &str) -> String {
    s.trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

const KNOWN_MAKES: &[&str] = &[
    "NIKONCORPORATION",
    "OMDIGITALSOLUTIONS",
    "RICOHIMAGINGCOMPANYLTD",
    "EASTMANKODAKCOMPANY",
    "LEICACAMERAAG",
    "PANASONIC",
    "HASSELBLAD",
    "FUJIFILM",
    "OLYMPUS",
    "SAMSUNG",
    "PENTAX",
    "CANON",
    "NIKON",
    "LEICA",
    "KODAK",
    "SIGMA",
    "RICOH",
    "SONY",
];

const MODEL_ALIASES: &[(&str, &str)] = &[
    ("Z62", "Z6II"),
    ("Z72", "Z7II"),
    ("EOS5DSR", "EOS5DS"),
    ("EOSR5M2", "EOSR5MARKII"),
    ("EOSR6M2", "EOSR6MARKII"),
    ("EOSREBELSL2", "EOS200D"),
    ("EOSKISSX9", "EOS200D"),
];

pub(super) fn strip_make(normalized: &str) -> &str {
    KNOWN_MAKES
        .iter()
        .find_map(|make| {
            normalized
                .strip_prefix(make)
                .filter(|rest| !rest.is_empty())
        })
        .unwrap_or(normalized)
}

fn aliased(a: &str, b: &str) -> bool {
    MODEL_ALIASES
        .iter()
        .any(|&(x, y)| (a == x && b == y) || (a == y && b == x))
}

pub(super) fn models_match(camera: &str, exif_normalized: &str) -> bool {
    let camera = normalize_model(camera);
    if camera == exif_normalized {
        return true;
    }
    let camera_core = strip_make(&camera);
    let exif_core = strip_make(exif_normalized);
    camera_core == exif_core || aliased(camera_core, exif_core)
}

pub(super) fn exif_models(make: Option<&str>, model: &str) -> Vec<String> {
    let make = make.map(str::trim).unwrap_or_default();
    if make.is_empty() {
        return vec![model.to_string()];
    }
    vec![model.to_string(), format!("{make} {model}")]
}

pub(super) fn camera_fits(camera: &str, make: Option<&str>, model: &str) -> bool {
    exif_models(make, model)
        .iter()
        .map(|candidate| normalize_model(candidate))
        .any(|needle| !needle.is_empty() && models_match(camera, &needle))
}
