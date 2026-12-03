const KEPT_SYMBOLS: [char; 2] = ['*', '+'];
const DROPPED_LETTERS: [char; 2] = ['f', 'F'];
const WHOLE_SUFFIX: &str = ".0";
const FULL_SCORE: usize = 200;

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Space,
    Number,
    Symbol,
    Text,
}

impl Class {
    fn of(c: char) -> Self {
        if c.is_ascii_whitespace() {
            Self::Space
        } else if c.is_ascii_digit() {
            Self::Number
        } else if c.is_ascii_punctuation() {
            Self::Symbol
        } else {
            Self::Text
        }
    }

    fn extends(self, c: char) -> bool {
        match self {
            Self::Number => c.is_ascii_digit() || c == '.',
            other => Self::of(c) == other,
        }
    }
}

pub(super) fn tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = runs(text).filter_map(token).collect();
    tokens.sort_unstable();
    tokens
}

fn runs(text: &str) -> impl Iterator<Item = (Class, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let class = Class::of(rest.chars().next()?);
        let end = rest
            .char_indices()
            .skip(1)
            .find(|&(_, c)| !class.extends(c))
            .map_or(rest.len(), |(index, _)| index);
        let (run, tail) = rest.split_at(end);
        rest = tail;
        Some((class, run))
    })
}

fn token((class, run): (Class, &str)) -> Option<String> {
    let mut chars = run.chars();
    let lone = chars.next().filter(|_| chars.next().is_none());
    let noise = lone.is_some_and(|c| {
        (c.is_ascii_punctuation() && !KEPT_SYMBOLS.contains(&c)) || DROPPED_LETTERS.contains(&c)
    });
    match class {
        Class::Space => None,
        _ if noise => None,
        Class::Number => Some(run.strip_suffix(WHOLE_SUFFIX).unwrap_or(run).to_string()),
        Class::Symbol | Class::Text => Some(run.to_lowercase()),
    }
}

pub(super) fn score(pattern: &[String], target: &[String]) -> i32 {
    if pattern.is_empty() || target.is_empty() {
        return 0;
    }
    let mut remaining = target.iter();
    let contained = pattern
        .iter()
        .all(|word| remaining.any(|candidate| candidate == word));
    if !contained {
        return 0;
    }
    i32::try_from(FULL_SCORE * pattern.len() / (pattern.len() + target.len())).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_runs_by_character_class() {
        assert_eq!(
            tokens("Sigma 85mm F1.4 DG DN | A"),
            ["1.4", "85", "a", "dg", "dn", "mm", "sigma"]
        );
        assert_eq!(
            tokens("f/2.0 * + -- F 10.0mm"),
            ["*", "+", "--", "10", "2", "mm"]
        );
        assert_eq!(tokens("ＦＥ　２４ｍｍ"), ["ｆｅ　２４ｍｍ"]);
        assert_eq!(tokens("Voigtländer 1:2"), ["1", "2", "voigtländer"]);
    }

    #[test]
    fn scores_only_contained_patterns() {
        let target = tokens("Tamron 70-180mm F2.8 Di III VXD A056");
        assert_eq!(score(&tokens("70-180mm F2.8"), &target), 200 * 4 / (4 + 10));
        assert_eq!(score(&target, &target), 100);
        assert_eq!(score(&tokens("70-180mm F2.8 G2"), &target), 0);
        assert_eq!(score(&tokens("A056 A056"), &target), 0);
        assert_eq!(score(&[], &target), 0);
    }
}
