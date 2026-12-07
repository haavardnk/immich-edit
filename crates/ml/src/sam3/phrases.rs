use std::path::Path;

use crate::runtime::ModelError;

pub const PROMPT_TOKENS: usize = 32;
pub const FEATURE_DIM: usize = 256;
const MAX_PHRASES: usize = 256;
const FEATURE_BYTES: usize = PROMPT_TOKENS * FEATURE_DIM * 4;

#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub text: String,
    pub mask: Vec<bool>,
    pub features: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhraseTable {
    phrases: Vec<Phrase>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ModelError> {
        let end = self
            .at
            .checked_add(n)
            .filter(|end| *end <= self.bytes.len());
        let Some(end) = end else {
            return Err(malformed("the phrase table ends early"));
        };
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ModelError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }
}

fn malformed(message: &str) -> ModelError {
    ModelError::Model(message.to_owned())
}

impl PhraseTable {
    pub fn read(path: &Path) -> Result<Self, ModelError> {
        let bytes = std::fs::read(path)
            .map_err(|e| ModelError::Model(format!("phrase table {}: {e}", path.display())))?;
        Self::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, ModelError> {
        let mut reader = Reader { bytes, at: 0 };
        let count = u32::from_le_bytes(reader.array::<4>()?) as usize;
        if count == 0 || count > MAX_PHRASES {
            return Err(malformed(
                "the phrase table has an implausible phrase count",
            ));
        }
        let mut phrases = Vec::with_capacity(count);
        for _ in 0..count {
            phrases.push(read_phrase(&mut reader)?);
        }
        if reader.at != bytes.len() {
            return Err(malformed("the phrase table has trailing bytes"));
        }
        Ok(Self { phrases })
    }

    pub fn get(&self, text: &str) -> Option<&Phrase> {
        self.phrases.iter().find(|p| p.text == text)
    }
}

fn read_phrase(reader: &mut Reader) -> Result<Phrase, ModelError> {
    let len = u16::from_le_bytes(reader.array::<2>()?) as usize;
    let text = std::str::from_utf8(reader.take(len)?)
        .map_err(|_| malformed("a phrase is not UTF-8"))?
        .to_owned();
    if text.is_empty() {
        return Err(malformed("a phrase is empty"));
    }
    let mask = reader
        .take(PROMPT_TOKENS)?
        .iter()
        .map(|b| match b {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(malformed("a phrase mask byte is not 0 or 1")),
        })
        .collect::<Result<Vec<bool>, ModelError>>()?;
    let features: Vec<f32> = reader
        .take(FEATURE_BYTES)?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();
    if !features.iter().all(|f| f.is_finite()) {
        return Err(malformed("a phrase has non-finite features"));
    }
    Ok(Phrase {
        text,
        mask,
        features,
    })
}

#[cfg(test)]
pub(crate) fn encode_table(phrases: &[(&str, u8, f32)]) -> Vec<u8> {
    let mut out = (phrases.len() as u32).to_le_bytes().to_vec();
    for (text, mask, feature) in phrases {
        out.extend((text.len() as u16).to_le_bytes());
        out.extend(text.as_bytes());
        out.extend(std::iter::repeat_n(*mask, PROMPT_TOKENS));
        for _ in 0..PROMPT_TOKENS * FEATURE_DIM {
            out.extend(feature.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_round_trips() {
        let bytes = encode_table(&[("face", 1, 0.5), ("iris of the eye", 0, -2.0)]);
        let table = PhraseTable::parse(&bytes).unwrap();
        assert!(table.get("face").is_some());
        let iris = table.get("iris of the eye").unwrap();
        assert_eq!(iris.mask.len(), PROMPT_TOKENS);
        assert!(iris.mask.iter().all(|m| !m));
        assert_eq!(iris.features.len(), PROMPT_TOKENS * FEATURE_DIM);
        assert!(iris.features.iter().all(|f| *f == -2.0));
        assert!(table.get("face").unwrap().mask.iter().all(|m| *m));
        assert!(table.get("lips").is_none());
    }

    fn error(bytes: &[u8]) -> String {
        PhraseTable::parse(bytes).unwrap_err().to_string()
    }

    #[test]
    fn malformed_tables_are_rejected() {
        let good = encode_table(&[("lips", 1, 0.0)]);
        assert!(error(&good[..good.len() - 1]).contains("ends early"));
        assert!(error(&[]).contains("ends early"));
        assert!(error(&0u32.to_le_bytes()).contains("phrase count"));
        assert!(error(&u32::MAX.to_le_bytes()).contains("phrase count"));

        let mut trailing = good.clone();
        trailing.push(0);
        assert!(error(&trailing).contains("trailing"));

        let mut bad_mask = good.clone();
        bad_mask[4 + 2 + 4] = 7;
        assert!(error(&bad_mask).contains("mask byte"));

        let mut bad_text = good.clone();
        bad_text[6] = 0xff;
        assert!(error(&bad_text).contains("UTF-8"));

        let nan = encode_table(&[("lips", 1, f32::NAN)]);
        assert!(error(&nan).contains("non-finite"));

        let empty = encode_table(&[("", 1, 0.0)]);
        assert!(error(&empty).contains("empty"));

        let mut huge_len = good;
        huge_len[4..6].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(error(&huge_len).contains("ends early"));
    }
}
