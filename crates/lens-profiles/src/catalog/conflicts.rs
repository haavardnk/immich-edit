use crate::names::{apertures, close, focal_range, fold, generations, words};

const NEUTRAL_WORDS: [&str; 16] = [
    "af",
    "art",
    "contemporary",
    "dx",
    "ef",
    "fe",
    "fx",
    "mf",
    "mm",
    "rf",
    "sports",
    "xc",
    "xf",
    "lens",
    "asph",
    "aspherical",
];
const MOUNT_LINES: [&str; 7] = ["e", "fe", "ef", "rf", "z", "xf", "xc"];
const SIGMA_LINES: [&str; 3] = ["art", "contemporary", "sports"];
const SIGMA_TAGS: [&str; 3] = ["[a]", "[c]", "[s]"];
const LEGACY_SIGMA_WORD: &str = "ex";
const STABILIZER_WORDS: [&str; 4] = ["is", "vr", "oss", "os"];

pub(super) fn generation_conflict(query_words: &[String], name: &str) -> bool {
    generations(&words(name))
        .iter()
        .any(|generation| !query_words.iter().any(|word| word == generation))
}

pub(super) fn line_conflict(query: &str, name: &str) -> bool {
    code_conflict(query, name)
        || match (sigma_line(query), sigma_line(name)) {
            (Some(asked), Some(found)) => asked != found,
            (Some(_), None) => {
                words(name).iter().any(|word| word == LEGACY_SIGMA_WORD)
                    && !words(query).iter().any(|word| word == LEGACY_SIGMA_WORD)
            }
            _ => false,
        }
}

pub(super) fn spec_conflict(query: &str, name: &str, maker: &[String]) -> bool {
    let focal = match (focal_range(query), focal_range(name)) {
        (Some((query_min, query_max)), Some((name_min, name_max))) => {
            !close(query_min, name_min) || !close(query_max, name_max)
        }
        _ => false,
    };
    let aperture = match (apertures(query), apertures(name)) {
        (Some(asked), Some(found)) => {
            !close(asked.0, found.0)
                || (variable(asked) != variable(found)
                    && !(covers(&words(query), name, maker) && covers(&words(name), query, maker)))
        }
        _ => false,
    };
    focal || aperture
}

fn variable((widest, narrowest): (f32, f32)) -> bool {
    !close(widest, narrowest)
}

pub(super) fn feature_conflict(query_words: &[String], name: &str) -> bool {
    let name_words = words(name);
    l_series(query_words) != l_series(&name_words)
        || name_words
            .iter()
            .any(|word| STABILIZER_WORDS.contains(&word.as_str()) && !query_words.contains(word))
}

fn l_series(words: &[String]) -> bool {
    let numeric = |word: &str| {
        let digits = word.strip_prefix('f').unwrap_or(word);
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    };
    words
        .iter()
        .enumerate()
        .any(|(index, word)| match word.strip_suffix('l') {
            Some("") => index > 0 && numeric(&words[index - 1]),
            Some(aperture) => numeric(aperture),
            None => false,
        })
}

fn code_conflict(query: &str, name: &str) -> bool {
    let codes = |text: &str| -> Vec<String> {
        words(text)
            .into_iter()
            .filter_map(|word| model_code(&word))
            .collect()
    };
    let asked = codes(query);
    let found = codes(name);
    !asked.is_empty() && !found.is_empty() && !asked.iter().any(|code| found.contains(code))
}

fn model_code(word: &str) -> Option<String> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let bytes = word.as_bytes();
    let first = *bytes.first()?;
    if first.is_ascii_alphabetic() {
        let count = digits(&word[1..]);
        let suffix = &word[1 + count..];
        ((2..=3).contains(&count)
            && suffix.len() <= 1
            && suffix.bytes().all(|b| b.is_ascii_alphabetic()))
        .then(|| word[..1 + count].to_string())
    } else {
        let count = digits(word);
        let suffix = &word[count..];
        ((2..=3).contains(&count) && suffix.len() == 1 && !matches!(suffix, "l" | "m" | "x"))
            .then(|| word.to_string())
    }
}

pub(super) fn mount_line_conflict(query_words: &[String], name: &str) -> bool {
    let lines = |words: &[String]| -> Vec<String> {
        words
            .iter()
            .filter(|word| MOUNT_LINES.contains(&word.as_str()))
            .cloned()
            .collect()
    };
    let asked = lines(query_words);
    let found = lines(&words(name));
    !asked.is_empty() && !found.is_empty() && !asked.iter().any(|line| found.contains(line))
}

fn sigma_line(text: &str) -> Option<char> {
    let lower = fold(text);
    let tagged = lower
        .split_once('|')
        .and_then(|(_, rest)| words(rest).into_iter().next())
        .or_else(|| {
            SIGMA_TAGS
                .iter()
                .find(|tag| lower.contains(*tag))
                .map(|tag| tag[1..2].to_string())
        })
        .and_then(|word| word.chars().next())
        .filter(|line| matches!(line, 'a' | 'c' | 's'));
    tagged.or_else(|| {
        words(&lower)
            .into_iter()
            .find(|word| SIGMA_LINES.contains(&word.as_str()))
            .and_then(|word| word.chars().next())
    })
}

pub(super) fn covers(query_words: &[String], name: &str, maker: &[String]) -> bool {
    let name_words = words(name);
    let name_generations = generations(&name_words);
    name_words.iter().all(|word| {
        if name_generations.contains(&word.as_str()) {
            return query_words.contains(word);
        }
        word.len() == 1
            || word.chars().any(|c| c.is_ascii_digit())
            || NEUTRAL_WORDS.contains(&word.as_str())
            || maker.contains(word)
            || query_words.contains(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::maker_key;

    #[test]
    fn generation_words_must_be_asked_for() {
        let first = words("Tamron 70-180mm F2.8 Di III VXD");
        assert!(generation_conflict(
            &first,
            "Tamron 70-180mm F/2.8 Di III VC VXD G2"
        ));
        assert!(!generation_conflict(
            &first,
            "Tamron 70-180mm f/2.8 Di III VXD A056"
        ));
        assert!(generation_conflict(
            &words("Sigma 24-70mm F2.8 DG DN | A"),
            "24-70mm F2.8 DG DN II | Art 024"
        ));
    }

    #[test]
    fn sigma_lines_must_agree() {
        let sports = "Sigma 150-600mm F5-6.3 DG OS HSM | S";
        assert!(line_conflict(
            sports,
            "Sigma 150-600mm f/5-6.3 DG OS HSM | C"
        ));
        assert!(!line_conflict(
            sports,
            "150-600mm F5-6.3 DG OS HSM | Sports 014"
        ));
        assert!(!line_conflict(
            "Sigma 24mm F1.4 DG HSM | A",
            "Sigma 24mm f/1.4 DG HSM | [A] Art 015"
        ));
        assert!(line_conflict(
            "Sigma 85mm F1.4 DG HSM | A",
            "Sigma 85mm f/1.4 EX DG HSM"
        ));
        assert!(!line_conflict(
            "Sigma 35mm F1.4 DG HSM | A",
            "Sigma 35mm f/1.4 DG HSM"
        ));
    }

    #[test]
    fn mount_lines_must_agree_when_both_named() {
        let apsc = words("Sony E 35mm F1.8 OSS");
        assert!(mount_line_conflict(&apsc, "FE 35mm f/1.8"));
        assert!(!mount_line_conflict(&apsc, "E 35mm f/1.8 OSS"));
        assert!(!mount_line_conflict(
            &words("Tamron 28-75mm F2.8 Di III RXD"),
            "E 28-75mm F2.8-2.8"
        ));
    }

    #[test]
    fn spec_and_model_codes_must_agree() {
        let none: [String; 0] = [];
        assert!(spec_conflict(
            "Canon EF 300mm f/4L",
            "Canon EF 70-300mm f/4-5.6L IS USM",
            &none
        ));
        assert!(spec_conflict(
            "Sigma 50mm f/2.8 EX",
            "Sigma 17-50mm f/2.8 EX DC HSM",
            &none
        ));
        assert!(!spec_conflict(
            "Sony FE 100-400mm F4.5 GM OSS",
            "FE 100-400mm f/4.5-5.6 GM OSS",
            &maker_key("Sony")
        ));
        assert!(spec_conflict(
            "Olympus M.Zuiko Digital ED 40-150mm F4.0 Pro",
            "Olympus M.Zuiko Digital ED 40-150mm f/4.0-5.6 R",
            &maker_key("Olympus")
        ));
        assert!(!spec_conflict(
            "Zeiss Batis 18mm F2.8",
            "Zeiss Batis 2.8/18",
            &none
        ));
        assert!(line_conflict(
            "Tamron SP 90mm f/2.8 Di VC USD 1:1 Macro (F017)",
            "Tamron SP 90mm F/2.8 Di VC USD MACRO 1:1 F004"
        ));
        assert!(!line_conflict(
            "Tamron 28-75mm F2.8 Di III VXD G2",
            "Tamron E 28-75mm F/2.8 Di III VXD G2 A063Z"
        ));
    }

    #[test]
    fn covers_requires_every_distinctive_word() {
        let query = words("Tamron 28-75mm F2.8 Di III RXD");
        let maker = maker_key("Tamron");
        assert!(covers(&query, "E 28-75mm F2.8-2.8", &maker));
        assert!(!covers(&query, "Tamron 28-75mm F2.8 Di III VXD G2", &maker));
        assert!(!covers(&query, "28-75mm F2.8 Di III VC", &maker));
    }
}
