//! A small BERT WordPiece tokenizer for `tokenizer.json` (the bge-small-en-v1.5 family): clean
//! text, lowercase, strip accents, split on whitespace and punctuation, greedy longest-match
//! WordPiece with the `##` continuation prefix, `[CLS] … [SEP]` framing, right padding.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use crate::contract::{EmbedderContract, HARD_MAX_LENGTH};

/// The tokenizer's special ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialIds {
    /// `[CLS]` (101).
    pub cls: i64,
    /// `[SEP]` (102).
    pub sep: i64,
    /// `[PAD]` (0).
    pub pad: i64,
    /// `[UNK]` (100).
    pub unk: i64,
}

/// A WordPiece tokenizer read from a `tokenizer.json`.
#[derive(Debug, Clone)]
pub struct BertTokenizer {
    vocab: HashMap<String, i64>,
    special: SpecialIds,
    lowercase: bool,
    strip_accents: bool,
    continuing_prefix: String,
    max_input_chars: usize,
    max_length: usize,
}

/// One encoded row: ids, attention mask and token type ids, all the same padded length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedRow {
    /// Padded token ids.
    pub ids: Vec<i64>,
    /// 1 for real tokens, 0 for padding.
    pub mask: Vec<i64>,
    /// Token type ids (all zeros for single-sequence BERT input).
    pub type_ids: Vec<i64>,
    /// How many real tokens (including the `[CLS]`/`[SEP]`) the sequence has.
    pub real_len: usize,
}

impl BertTokenizer {
    /// Read a tokenizer from a `tokenizer.json` file.
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Self::from_json(&text)
    }

    /// Read a tokenizer from a `tokenizer.json` document.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let document: Value =
            serde_json::from_str(text).map_err(|error| format!("tokenizer.json: {error}"))?;
        let model = document
            .get("model")
            .ok_or_else(|| "tokenizer.json: no `model`".to_string())?;
        let vocab_value = model
            .get("vocab")
            .and_then(Value::as_object)
            .ok_or_else(|| "tokenizer.json: no `model.vocab`".to_string())?;
        let mut vocab: HashMap<String, i64> = HashMap::with_capacity(vocab_value.len());
        for (token, id) in vocab_value {
            if let Some(number) = id.as_i64() {
                vocab.insert(token.clone(), number);
            }
        }
        // special tokens from `added_tokens` (authoritative), else the vocab
        let mut special_map: HashMap<String, i64> = HashMap::new();
        if let Some(added) = document.get("added_tokens").and_then(Value::as_array) {
            for token in added {
                if let (Some(content), Some(id)) = (
                    token.get("content").and_then(Value::as_str),
                    token.get("id").and_then(Value::as_i64),
                ) {
                    special_map.insert(content.to_string(), id);
                }
            }
        }
        let special_id = |token: &str, fallback: i64| -> i64 {
            special_map
                .get(token)
                .copied()
                .or_else(|| vocab.get(token).copied())
                .unwrap_or(fallback)
        };
        let special = SpecialIds {
            cls: special_id("[CLS]", 101),
            sep: special_id("[SEP]", 102),
            pad: special_id("[PAD]", 0),
            unk: special_id("[UNK]", 100),
        };
        let lowercase = document
            .get("normalizer")
            .and_then(|normalizer| normalizer.get("lowercase"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let strip_accents = document
            .get("normalizer")
            .and_then(|normalizer| normalizer.get("strip_accents"))
            .and_then(Value::as_bool)
            .unwrap_or(lowercase);
        let continuing_prefix = model
            .get("continuing_subword_prefix")
            .and_then(Value::as_str)
            .unwrap_or("##")
            .to_string();
        let max_input_chars = model
            .get("max_input_chars_per_word")
            .and_then(Value::as_u64)
            .unwrap_or(100) as usize;
        if vocab.is_empty() {
            return Err("tokenizer.json: empty vocabulary".to_string());
        }
        Ok(Self {
            vocab,
            special,
            lowercase,
            strip_accents,
            continuing_prefix,
            max_input_chars,
            max_length: HARD_MAX_LENGTH,
        })
    }

    /// The special token ids the tokenizer resolved.
    pub fn special(&self) -> &SpecialIds {
        &self.special
    }

    /// Encode one text to ids without padding: `[CLS]` tokens `[SEP]`, truncated to `max_len`
    /// tokens in total (`tail`: the first `max_len - 1` word tokens then `[SEP]`).
    pub fn encode(&self, text: &str) -> (Vec<i64>, usize) {
        let mut ids: Vec<i64> = Vec::new();
        for word in self.basic_tokenize(text) {
            ids.extend(self.wordpiece(&word));
        }
        ids.truncate(self.max_length - 1);
        let mut out = Vec::with_capacity(ids.len() + 2);
        out.push(self.special.cls);
        out.extend(ids);
        out.push(self.special.sep);
        let real = out.len();
        (out, real)
    }

    /// Encode one text and pad it to the contract's fixed padding class: ids, attention mask and
    /// token type ids of `contract.padded_len(real_len)` length.
    pub fn encode_padded(&self, text: &str, contract: &EmbedderContract) -> EncodedRow {
        let mut ids = Vec::new();
        for word in self.basic_tokenize(text) {
            ids.extend(self.wordpiece(&word));
        }
        ids.truncate(self.max_length - 1);
        let mut seq = Vec::with_capacity(ids.len() + 2);
        seq.push(self.special.cls);
        seq.extend(ids);
        seq.push(self.special.sep);
        let real_len = seq.len();
        let padded = contract.padded_len(real_len);
        let mask = {
            let mut mask = vec![0i64; padded];
            for slot in mask.iter_mut().take(real_len.min(padded)) {
                *slot = 1;
            }
            mask
        };
        seq.resize(padded, self.special.pad);
        EncodedRow {
            ids: seq,
            mask,
            type_ids: vec![0i64; padded],
            real_len,
        }
    }

    /// Set the tokenizer's sequence limit (the contract `max_length`).
    pub fn set_max_length(&mut self, max_length: usize) {
        self.max_length = max_length.clamp(1, HARD_MAX_LENGTH);
    }

    /// Basic tokenization: clean text, lowercase, strip accents, split on whitespace and
    /// punctuation.
    fn basic_tokenize(&self, text: &str) -> Vec<String> {
        let mut cleaned = String::with_capacity(text.len());
        for ch in text.chars() {
            if ch == '\u{FFFD}' || ch == '\u{0000}' {
                continue;
            }
            if ch.is_control() && ch != '\t' && ch != '\n' && ch != '\r' {
                continue;
            }
            if ch.is_whitespace() {
                cleaned.push(' ');
                continue;
            }
            let mut c = ch;
            if self.lowercase {
                c = c.to_lowercase().next().unwrap_or(c);
            }
            if self.strip_accents {
                c = strip_accent(c);
            }
            if is_punctuation(c) {
                cleaned.push(' ');
                cleaned.push(c);
                cleaned.push(' ');
            } else {
                cleaned.push(c);
            }
        }
        cleaned.split_whitespace().map(str::to_string).collect()
    }

    /// Greedy longest-match WordPiece for one basic token.
    fn wordpiece(&self, word: &str) -> Vec<i64> {
        let chars: Vec<char> = word.chars().collect();
        if chars.len() > self.max_input_chars {
            return vec![self.special.unk];
        }
        let mut ids = Vec::new();
        let mut start = 0usize;
        while start < chars.len() {
            let mut end = chars.len();
            let mut matched: Option<(i64, usize)> = None;
            while start < end {
                let piece: String = if start == 0 {
                    chars[start..end].iter().collect()
                } else {
                    format!(
                        "{}{}",
                        self.continuing_prefix,
                        chars[start..end].iter().collect::<String>()
                    )
                };
                if let Some(id) = self.vocab.get(&piece) {
                    matched = Some((*id, end));
                    break;
                }
                end -= 1;
            }
            match matched {
                Some((id, next_start)) => {
                    ids.push(id);
                    start = next_start;
                }
                None => return vec![self.special.unk],
            }
        }
        ids
    }
}

/// Whether a char is punctuation for the basic tokenizer (ASCII punctuation plus the common
/// Unicode punctuation blocks).
fn is_punctuation(ch: char) -> bool {
    if ch.is_ascii_punctuation() {
        return true;
    }
    matches!(
        ch,
        '\u{2010}'..='\u{2027}'
            | '\u{2030}'..='\u{205E}'
            | '\u{00A1}'
            | '\u{00BF}'
            | '\u{00AB}'
            | '\u{00BB}'
            | '\u{3001}'..='\u{3003}'
            | '\u{FF0C}'
            | '\u{FF0E}'
    )
}

/// Strip an accent from a Latin character (the BertNormalizer accent strip for the letters that
/// occur in English/European text). Unknown characters pass through unchanged.
fn strip_accent(ch: char) -> char {
    const TABLE: &[(&str, char)] = &[
        ("àáâãäåāăąÀÁÂÃÄÅĀĂĄ", 'a'),
        ("çćĉċčÇĆĈĊČ", 'c'),
        ("ďđĎĐ", 'd'),
        ("èéêëēĕėęěÈÉÊËĒĔĖĘĚ", 'e'),
        ("ĝğġģĜĞĠĢ", 'g'),
        ("ĥħĤĦ", 'h'),
        ("ìíîïĩīĭįıÌÍÎÏĨĪĬĮ", 'i'),
        ("ĵĴ", 'j'),
        ("ķĶ", 'k'),
        ("ĺļľłĹĻĽŁ", 'l'),
        ("ñńņňÑŃŅŇ", 'n'),
        ("òóôõöøōŏőÒÓÔÕÖØŌŎŐ", 'o'),
        ("ŕŗřŔŖŘ", 'r'),
        ("śŝşšŚŜŞŠ", 's'),
        ("ţťŧŢŤŦ", 't'),
        ("ùúûüũūŭůűųÙÚÛÜŨŪŬŮŰŲ", 'u'),
        ("ŵŴ", 'w'),
        ("ýÿŷÝŸŶ", 'y'),
        ("źżžŹŻŽ", 'z'),
    ];
    for (letters, plain) in TABLE {
        if letters.contains(ch) {
            return *plain;
        }
    }
    ch
}
