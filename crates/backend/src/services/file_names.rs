use std::collections::HashSet;

use chrono::NaiveDate;

use crate::error::AppError;

const MAX_TEMPLATE_CHARS: usize = 64;
const FALLBACK_STEM: &str = "export";
const UNDATED: &str = "undated";

fn forbidden(c: char) -> bool {
    c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

fn invalid(message: String) -> AppError {
    AppError::BadRequest(message)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    Name,
    Date,
    Seq,
    Preset,
}

pub struct NameRules {
    pub default: &'static str,
    pub tokens: &'static [(&'static str, Token)],
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Text(String),
    Token(Token),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seq {
    pub position: u32,
    pub total: u32,
}

impl Seq {
    pub const SINGLE: Self = Self {
        position: 1,
        total: 1,
    };
}

pub struct NameContext<'a> {
    pub original: &'a str,
    pub date: Option<NaiveDate>,
    pub seq: Seq,
    pub preset: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameTemplate {
    parts: Vec<Part>,
}

impl NameRules {
    pub fn parse(&self, raw: Option<&str>) -> Result<NameTemplate, AppError> {
        let source = raw
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(self.default);
        if source.chars().count() > MAX_TEMPLATE_CHARS {
            return Err(invalid("Filename template is too long".into()));
        }
        if source.chars().any(forbidden) {
            return Err(invalid(
                "Filename template contains a character that is not allowed in file names".into(),
            ));
        }
        let mut parts = Vec::new();
        let mut rest = source;
        while let Some(at) = rest.find(['{', '}']) {
            if at > 0 {
                parts.push(Part::Text(rest[..at].to_string()));
            }
            if rest[at..].starts_with('}') {
                return Err(invalid("Filename template has an unmatched }".into()));
            }
            let close = rest[at..]
                .find('}')
                .ok_or_else(|| invalid("Filename template has an unmatched {".into()))?;
            let name = &rest[at + 1..at + close];
            let (_, token) = self
                .tokens
                .iter()
                .find(|(known, _)| *known == name)
                .ok_or_else(|| invalid(format!("Unknown filename token {{{name}}}")))?;
            parts.push(Part::Token(*token));
            rest = &rest[at + close + 1..];
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_string()));
        }
        Ok(NameTemplate { parts })
    }
}

impl NameTemplate {
    pub fn render(&self, ctx: &NameContext<'_>) -> String {
        let width = ctx.seq.total.max(1).to_string().len();
        let rendered: String = self
            .parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.clone(),
                Part::Token(Token::Name) => clean_stem(ctx.original),
                Part::Token(Token::Date) => ctx
                    .date
                    .map_or_else(|| UNDATED.into(), |d| d.format("%Y-%m-%d").to_string()),
                Part::Token(Token::Seq) => format!("{:0width$}", ctx.seq.position),
                Part::Token(Token::Preset) => ctx.preset.map(clean_name).unwrap_or_default(),
            })
            .collect();
        let trimmed = rendered.trim_matches(|c: char| c.is_whitespace() || c == '.');
        if trimmed.is_empty() {
            FALLBACK_STEM.into()
        } else {
            trimmed.to_string()
        }
    }
}

fn clean_stem(original: &str) -> String {
    clean_name(original.rsplit_once('.').map_or(original, |(s, _)| s))
}

pub fn clean_name(name: &str) -> String {
    name.chars()
        .map(|c| if forbidden(c) { '_' } else { c })
        .collect()
}

pub fn resolve_filename(stem: &str, extension: &str, existing: &[String]) -> String {
    let lower: HashSet<String> = existing.iter().map(|n| n.to_ascii_lowercase()).collect();
    let mut n: u32 = 1;
    loop {
        let candidate = if n == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}_{n}.{extension}")
        };
        if !lower.contains(&candidate.to_ascii_lowercase()) {
            return candidate;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::services::export::EXPORT_NAMES;

    const CASES: &str = include_str!("file_names_cases.json");

    fn render(case: &Value) -> Result<String, String> {
        let template = EXPORT_NAMES
            .parse(case["template"].as_str())
            .map_err(|e| match e {
                AppError::BadRequest(message) => message,
                other => format!("{other:?}"),
            })?;
        let date = case["date"]
            .as_str()
            .map(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap());
        let seq = Seq {
            position: case["position"].as_u64().unwrap_or(1) as u32,
            total: case["total"].as_u64().unwrap_or(1) as u32,
        };
        Ok(template.render(&NameContext {
            original: case["original"].as_str().unwrap_or("IMG_0001.ARW"),
            date,
            seq,
            preset: case["preset"].as_str(),
        }))
    }

    #[test]
    fn shared_cases_match() {
        let cases: Vec<Value> = serde_json::from_str(CASES).unwrap();
        for case in &cases {
            let got = render(case);
            match (case["expect"].as_str(), case["error"].as_str()) {
                (Some(want), _) => assert_eq!(got, Ok(want.to_string()), "{case}"),
                (_, Some(want)) => assert_eq!(got, Err(want.to_string()), "{case}"),
                _ => panic!("case without expect or error: {case}"),
            }
        }
    }
}
