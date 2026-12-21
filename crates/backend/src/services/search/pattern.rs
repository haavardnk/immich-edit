pub fn literal(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, '\\' | '%' | '_' | '＼' | '﹨' | '∖' | '％' | '﹪' | '＿') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern
}

#[cfg(test)]
mod tests {
    use super::literal;

    #[test]
    fn wildcards_and_the_escape_match_only_themselves() {
        let cases = [
            ("_edit", "\\_edit"),
            ("100%", "100\\%"),
            ("a\\b", "a\\\\b"),
            ("DSCF4120", "DSCF4120"),
            ("ærø_%", "ærø\\_\\%"),
            ("＿edit％﹪＼﹨∖", "\\＿edit\\％\\﹪\\＼\\﹨\\∖"),
        ];
        for (text, expected) in cases {
            let pattern = literal(text);
            if pattern != expected {
                panic!("{text:?} became {pattern:?}");
            }
        }
    }
}
