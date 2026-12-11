//! Shared types and helpers used across all docintel crates.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Axis-aligned bounding box in PDF points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BBox {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl BBox {
    /// Smallest box containing both `self` and `o`.
    pub fn union(&self, o: &BBox) -> BBox {
        BBox {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextSource {
    TextLayer,
    Ocr,
    PlainText,
}

#[derive(Clone, Debug)]
pub struct PageText {
    pub page_no: u32,
    pub width_pt: f32,
    pub height_pt: f32,
    pub text: String,
    /// One entry per char of `text`; `None` for synthetic chars (inserted `\n`, spaces).
    pub boxes: Vec<Option<BBox>>,
    pub source: TextSource,
    pub ocr_confidence: Option<f32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocMeta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct ExtractedDoc {
    pub meta: DocMeta,
    pub pages: Vec<PageText>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub id: String,
    pub doc_id: String,
    pub page_no: u32,
    pub seq: u32,
    pub page_char_start: usize,
    pub page_char_end: usize,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Citation {
    pub doc_id: String,
    pub path: String,
    pub page: u32,
    pub char_start: usize,
    pub char_end: usize,
    pub boxes: Vec<BBox>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub source: TextSource,
    pub ocr_confidence: Option<f32>,
    pub quote: String,
}

/// Stable document id: first 16 hex chars of blake3(rel_path).
pub fn doc_id_for(rel_path: &str) -> String {
    blake3::hash(rel_path.as_bytes()).to_hex()[..16].to_string()
}

/// Chunk id in the form `{doc_id}:{page}:{seq}`.
pub fn chunk_id(doc_id: &str, page: u32, seq: u32) -> String {
    format!("{doc_id}:{page}:{seq}")
}

fn byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(b, _)| b)
}

/// Slice `s` by char indices `[start, end)`, clamped to the string length.
pub fn char_slice(s: &str, start: usize, end: usize) -> &str {
    let b0 = byte_idx(s, start);
    let b1 = byte_idx(s, end.max(start));
    &s[b0..b1]
}

/// 1-based (line, column) of the char at `char_idx`, counting chars.
pub fn line_col(text: &str, char_idx: usize) -> (u32, u32) {
    let (mut line, mut col) = (1u32, 1u32);
    for c in text.chars().take(char_idx) {
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn doc_id_is_stable_16_hex() {
        let a = doc_id_for("papers/a.pdf");
        assert_eq!(a.len(), 16);
        assert_eq!(a, doc_id_for("papers/a.pdf"));
        assert_ne!(a, doc_id_for("papers/b.pdf"));
    }
    #[test]
    fn chunk_id_format() {
        assert_eq!(chunk_id("abc", 7, 2), "abc:7:2");
    }
    #[test]
    fn char_slice_uses_chars() {
        assert_eq!(char_slice("äöü-x", 1, 3), "öü");
    }
    #[test]
    fn bbox_union() {
        let u = BBox {
            x0: 1.,
            y0: 2.,
            x1: 3.,
            y1: 4.,
        }
        .union(&BBox {
            x0: 0.,
            y0: 3.,
            x1: 5.,
            y1: 4.,
        });
        assert_eq!(
            u,
            BBox {
                x0: 0.,
                y0: 2.,
                x1: 5.,
                y1: 4.
            }
        );
    }
    #[test]
    fn line_col_counts_chars_one_based() {
        assert_eq!(line_col("ab\ncd", 3), (2, 1));
        assert_eq!(line_col("ab\ncd", 1), (1, 2));
    }
}
