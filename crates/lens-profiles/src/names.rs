const CORPORATE_WORDS: [&str; 10] = [
    "ag",
    "camera",
    "co",
    "company",
    "computer",
    "corp",
    "corporation",
    "imaging",
    "inc",
    "ltd",
];
const GENERATION_WORDS: [&str; 7] = ["ii", "iii", "iv", "g2", "g3", "mkii", "mkiii"];
const SPEC_TOLERANCE: f32 = 0.01;
const ACCESSORY_SEPARATOR: &str = " + ";
const CONVERTER_WORDS: [&str; 9] = [
    "teleconverter",
    "extender",
    "converter",
    "conv",
    "tc",
    "uwc",
    "booster",
    "reducer",
    "magnifier",
];
const FACTOR_MARKS: [char; 2] = ['x', '×'];

pub(crate) fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

pub(crate) fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn maker_key(maker: &str) -> Vec<String> {
    words(maker)
        .into_iter()
        .take_while(|word| !CORPORATE_WORDS.contains(&word.as_str()))
        .collect()
}

pub(crate) fn same_maker(a: &[String], b: &[String]) -> bool {
    !a.is_empty()
        && !b.is_empty()
        && (a.iter().all(|word| b.contains(word)) || b.iter().all(|word| a.contains(word)))
}

pub(crate) fn generations(words: &[String]) -> Vec<&str> {
    words
        .iter()
        .enumerate()
        .filter(|(index, word)| {
            GENERATION_WORDS.contains(&word.as_str()) && (*index == 0 || words[index - 1] != "di")
        })
        .map(|(_, word)| word.as_str())
        .collect()
}

pub(crate) fn converted(text: &str) -> bool {
    text.split_once(ACCESSORY_SEPARATOR)
        .is_some_and(|(_, accessory)| {
            let accessory = fold(accessory);
            words(&accessory)
                .iter()
                .any(|word| CONVERTER_WORDS.contains(&word.as_str()))
                || accessory.match_indices(FACTOR_MARKS).any(|(index, _)| {
                    let before = accessory[..index].chars().next_back();
                    let after = accessory[index..].chars().nth(1);
                    before.is_some_and(|c| c.is_ascii_digit())
                        && after.is_none_or(|c| !c.is_alphanumeric())
                })
        })
}

pub(crate) fn focal_range(text: &str) -> Option<(f32, f32)> {
    let lower = text.to_ascii_lowercase();
    lower.match_indices("mm").find_map(|(index, _)| {
        let head = lower[..index].trim_end();
        let start = head
            .bytes()
            .rposition(|b| !(b.is_ascii_digit() || b == b'.' || b == b'-'))
            .map_or(0, |i| i + 1);
        let mut parts = head[start..]
            .trim_start_matches('.')
            .trim_matches('-')
            .split('-');
        let min = parse_number(parts.next()?)?;
        let max = match parts.next() {
            Some(part) => parse_number(part)?,
            None => min,
        };
        (parts.next().is_none() && max >= min).then_some((min, max))
    })
}

pub(crate) fn max_aperture(text: &str) -> Option<f32> {
    apertures(text).map(|(widest, _)| widest)
}

pub(crate) fn apertures(text: &str) -> Option<(f32, f32)> {
    let bytes = text.as_bytes();
    (0..bytes.len()).find_map(|i| {
        let rest = match bytes[i] {
            b'f' | b'F'
                if i == 0
                    || !bytes[i - 1].is_ascii_alphabetic()
                    || text[..i].to_ascii_lowercase().ends_with("mm") =>
            {
                &text[i + 1..]
            }
            b'1' if bytes.get(i + 1) == Some(&b':')
                && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) =>
            {
                &text[i + 2..]
            }
            _ => return None,
        };
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let (widest, rest) = leading_number(rest)?;
        let narrowest = rest
            .strip_prefix('-')
            .map(|rest| rest.trim_start_matches(['f', 'F', '/']))
            .and_then(leading_number)
            .map_or(widest, |(narrowest, _)| narrowest);
        Some((widest, narrowest.max(widest)))
    })
}

fn leading_number(text: &str) -> Option<(f32, &str)> {
    let end = text
        .bytes()
        .position(|b| !(b.is_ascii_digit() || b == b'.'))
        .unwrap_or(text.len());
    parse_number(&text[..end]).map(|number| (number, &text[end..]))
}

pub(crate) fn close(a: f32, b: f32) -> bool {
    a > 0.0 && b > 0.0 && (a / b - 1.0).abs() <= SPEC_TOLERANCE
}

fn parse_number(text: &str) -> Option<f32> {
    text.trim_end_matches('.')
        .parse::<f32>()
        .ok()
        .filter(|value| *value > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_focal_ranges() {
        for (text, expected) in [
            ("Tamron 70-180mm F2.8 Di III VXD", Some((70.0, 180.0))),
            ("Sigma 85mm F1.4 DG DN | A", Some((85.0, 85.0))),
            (
                "Tamron 50-400 mm F4.5-6.3 Di III VC VXD",
                Some((50.0, 400.0)),
            ),
            ("XF35mmF1.4 R", Some((35.0, 35.0))),
            ("OLYMPUS M.12-40mm F2.8", Some((12.0, 40.0))),
            ("Touit 2.8/12", None),
            ("Viltrox lens", None),
        ] {
            assert_eq!(focal_range(text), expected, "{text}");
        }
    }

    #[test]
    fn parses_max_apertures() {
        for (text, expected) in [
            ("Tamron 70-180mm F2.8 Di III VXD", Some(2.8)),
            ("Tamron 35-150mm F2-F2.8 Di III VXD", Some(2.0)),
            ("Nikkor Z 24-70mm f/4 S", Some(4.0)),
            ("XF35mmF1.4 R", Some(1.4)),
            ("Tokina FiRIN 20mm F2 FE MF", Some(2.0)),
            ("Lumix G Vario 12-60/F3.5-5.6", Some(3.5)),
            ("Tamron 20mm F2.8 Di III OSD M1:2", Some(2.8)),
            ("Leica DG Summilux 25mm 1:1.4", Some(1.4)),
            ("Zeiss Touit 2.8/12", None),
        ] {
            assert_eq!(max_aperture(text), expected, "{text}");
        }
        assert_eq!(
            apertures("Tamron 35-150mm F2-F2.8 Di III VXD"),
            Some((2.0, 2.8))
        );
        assert_eq!(apertures("FE 100-400mm f/4.5-5.6 GM OSS"), Some((4.5, 5.6)));
        assert_eq!(apertures("Sigma 35mm F1.4 DG DN | A"), Some((1.4, 1.4)));
    }

    #[test]
    fn maker_keys_drop_corporate_suffixes() {
        assert_eq!(maker_key("NIKON CORPORATION"), ["nikon"]);
        assert_eq!(maker_key("Ricoh imaging company, ltd."), ["ricoh"]);
        assert_eq!(maker_key("Voigtländer"), ["voigtlander"]);
        assert!(same_maker(&maker_key("Zeiss"), &maker_key("Carl Zeiss")));
        assert!(!same_maker(&maker_key("Sigma"), &maker_key("Sony")));
    }

    #[test]
    fn generation_words_skip_di_series() {
        assert!(generations(&words("Tamron 17-70mm F2.8 Di III-A VC RXD")).is_empty());
        assert_eq!(
            generations(&words("Tamron 28-75mm F2.8 Di III VXD G2")),
            ["g2"]
        );
    }

    #[test]
    fn converters_are_recognised_in_accessories() {
        for text in [
            "Sony FE 70-200mm F2.8 GM OSS + 2X Teleconverter",
            "Canon RF 70-200mm F2.8 L IS USM Z + RF2x",
            "Fujifilm XF 100-400mm f/4.5-5.6 R LM OIS WR + 1.4× conv.",
            "Lumix G 14mm f/2.5 Asph. + GWC1 0.79×",
            "Nikkor AF-S 400mm f/2.8G ED + converter TC-14EIII",
            "FE 28mm f/2 + Sony SEL075 UWC",
            "Canon EF 50mm f/1.4 USM + Metabones Speed Booster",
        ] {
            assert!(converted(text), "{text}");
        }
        for text in [
            "Sigma 24mm F1.4 DG HSM | A + MC-11",
            "Sony FE 21mm F2.8 (SEL28F20 + SEL075UWC)",
            "Tamron SP 90mm f/2.8 Di VC USD 1:1 Macro",
        ] {
            assert!(!converted(text), "{text}");
        }
    }
}
