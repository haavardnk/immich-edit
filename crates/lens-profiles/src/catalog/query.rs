use super::Catalog;
use crate::names::{converted, focal_range, max_aperture, words};

pub(super) const ALTERNATIVE_SEPARATOR: &str = " or ";
const FOCAL_SLACK: f32 = 0.05;
const APERTURE_SLACK: f32 = 0.05;
const CUT_MARKERS: [&str; 3] = [" + ", " | ", " ("];
const TRAILING_WORDS: [&str; 6] = ["AF", "MF", "FE", "E", "XF", "X"];

pub(super) struct Alternative {
    pub(super) text: String,
    pub(super) words: Vec<String>,
    pub(super) maker: Option<Vec<String>>,
    pub(super) focal: Option<(f32, f32)>,
    pub(super) aperture: Option<f32>,
    pub(super) converted: bool,
    pub(super) variants: Vec<String>,
}

pub(super) fn parse(
    catalog: &Catalog,
    text: &str,
    focal: Option<f32>,
    aperture: Option<f32>,
) -> Vec<Alternative> {
    let all: Vec<Alternative> = text
        .split(ALTERNATIVE_SEPARATOR)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| alternative(catalog, part))
        .collect();
    let by_focal = narrow(all, focal, |alternative, focal| {
        alternative.focal.is_some_and(|(min, max)| {
            focal >= min * (1.0 - FOCAL_SLACK) && focal <= max * (1.0 + FOCAL_SLACK)
        })
    });
    narrow(by_focal, aperture, |alternative, aperture| {
        alternative
            .aperture
            .is_some_and(|widest| widest <= aperture * (1.0 + APERTURE_SLACK))
    })
}

fn narrow(
    all: Vec<Alternative>,
    shot: Option<f32>,
    fits: impl Fn(&Alternative, f32) -> bool,
) -> Vec<Alternative> {
    let Some(shot) = shot.filter(|_| all.len() > 1) else {
        return all;
    };
    let (fitting, other): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|alternative| fits(alternative, shot));
    if fitting.is_empty() { other } else { fitting }
}

fn alternative(catalog: &Catalog, text: &str) -> Alternative {
    let maker = catalog.leading_maker(text);
    let mut variants = Vec::new();
    let mut current = text.to_string();
    push(&mut variants, &current);
    if let Some((_, count)) = maker {
        current = skip_words(&current, count).to_string();
        push(&mut variants, &current);
    }
    for marker in CUT_MARKERS {
        if let Some(index) = current.find(marker) {
            current.truncate(index);
            push(&mut variants, &current);
        }
    }
    current = drop_trailing_tags(&current);
    push(&mut variants, &current);
    current = strip_mm(&current);
    push(&mut variants, &current);
    Alternative {
        text: text.to_string(),
        words: words(text),
        maker: maker.map(|(key, _)| key.to_vec()),
        focal: focal_range(text),
        aperture: max_aperture(text),
        converted: converted(text),
        variants,
    }
}

fn push(variants: &mut Vec<String>, variant: &str) {
    let variant = variant.trim();
    let has_number = variant.bytes().any(|b| b.is_ascii_digit());
    if has_number && !variants.iter().any(|existing| existing == variant) {
        variants.push(variant.to_string());
    }
}

fn skip_words(text: &str, count: usize) -> &str {
    let mut rest = text;
    for _ in 0..count {
        rest = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
        rest = rest.trim_start_matches(char::is_alphanumeric);
    }
    rest.trim_start_matches(|c: char| !c.is_alphanumeric())
}

fn drop_trailing_tags(text: &str) -> String {
    let mut tokens: Vec<&str> = text.split_whitespace().collect();
    while tokens.len() > 1
        && tokens
            .last()
            .is_some_and(|token| TRAILING_WORDS.contains(token))
    {
        tokens.pop();
    }
    tokens.join(" ")
}

fn strip_mm(text: &str) -> String {
    text.split_whitespace()
        .map(|token| {
            let lower = token.to_ascii_lowercase();
            match lower.find("mm") {
                Some(index) if index > 0 && token.as_bytes()[index - 1].is_ascii_digit() => {
                    format!("{}{}", &token[..index], &token[index + 2..])
                }
                _ => token.to_string(),
            }
        })
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
