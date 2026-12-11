//! docintel-chunker: see docs/superpowers/specs/2026-12-11-docintel-design.md section 3.

use docintel_core::{chunk_id, Chunk, PageText};

pub const TARGET_WORDS: usize = 300;
pub const MAX_WORDS: usize = 400;

/// A word as a char-index range `[start, end)` into the page text.
#[derive(Clone, Copy)]
struct Word {
    start: usize,
    end: usize,
}

/// Split pages into page-bounded chunks. Offsets are char indices into
/// `PageText::text`; chunk boundaries always fall on word edges, so chunk text
/// never has leading/trailing whitespace and is an exact slice of the page.
pub fn chunk_pages(doc_id: &str, pages: &[PageText]) -> Vec<Chunk> {
    let mut out = Vec::new();
    for page in pages {
        let chars: Vec<char> = page.text.chars().collect();
        let words = split_words(&chars);
        for (seq, (a, b)) in group(&chars, &words).into_iter().enumerate() {
            let seq = seq as u32;
            let (start, end) = (words[a].start, words[b - 1].end);
            out.push(Chunk {
                id: chunk_id(doc_id, page.page_no, seq),
                doc_id: doc_id.to_string(),
                page_no: page.page_no,
                seq,
                page_char_start: start,
                page_char_end: end,
                text: chars[start..end].iter().collect(),
            });
        }
    }
    out
}

fn split_words(chars: &[char]) -> Vec<Word> {
    let mut words = Vec::new();
    let mut start = None;
    for (i, c) in chars.iter().enumerate() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                words.push(Word { start: s, end: i });
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        words.push(Word {
            start: s,
            end: chars.len(),
        });
    }
    words
}

/// True if a paragraph boundary lies between words `prev` and `next`:
/// a blank line, or a line ending in `.` followed by a line starting uppercase.
fn is_paragraph_break(chars: &[char], prev: Word, next: Word) -> bool {
    let gap = &chars[prev.end..next.start];
    let newlines = gap.iter().filter(|&&c| c == '\n').count();
    newlines >= 2
        || (newlines == 1 && chars[prev.end - 1] == '.' && chars[next.start].is_uppercase())
}

fn ends_sentence(chars: &[char], w: Word) -> bool {
    chars[w.end - 1] == '.'
}

/// Paragraphs as word-index ranges, with paragraphs > MAX_WORDS pre-split.
fn paragraphs(chars: &[char], words: &[Word]) -> Vec<(usize, usize)> {
    let mut paras = Vec::new();
    let mut start = 0;
    for i in 1..=words.len() {
        if i == words.len() || is_paragraph_break(chars, words[i - 1], words[i]) {
            split_long(chars, words, start, i, &mut paras);
            start = i;
        }
    }
    paras
}

/// Split `[a, b)` into pieces of at most MAX_WORDS, cutting at the sentence end
/// nearest TARGET_WORDS, else after exactly TARGET_WORDS words.
fn split_long(
    chars: &[char],
    words: &[Word],
    mut a: usize,
    b: usize,
    out: &mut Vec<(usize, usize)>,
) {
    while b - a > MAX_WORDS {
        let n = (1..=MAX_WORDS)
            .filter(|&n| ends_sentence(chars, words[a + n - 1]))
            .min_by_key(|&n| n.abs_diff(TARGET_WORDS))
            .unwrap_or(TARGET_WORDS);
        out.push((a, a + n));
        a += n;
    }
    if b > a {
        out.push((a, b));
    }
}

/// Accumulate paragraphs into chunks of >= TARGET_WORDS, never exceeding MAX_WORDS.
fn group(chars: &[char], words: &[Word]) -> Vec<(usize, usize)> {
    let mut chunks = Vec::new();
    let mut cur: Option<(usize, usize)> = None;
    for (a, b) in paragraphs(chars, words) {
        cur = match cur {
            Some((ca, cb)) if b - ca > MAX_WORDS => {
                chunks.push((ca, cb));
                Some((a, b))
            }
            Some((ca, _)) => Some((ca, b)),
            None => Some((a, b)),
        };
        if let Some((ca, cb)) = cur {
            if cb - ca >= TARGET_WORDS {
                chunks.push((ca, cb));
                cur = None;
            }
        }
    }
    chunks.extend(cur);
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;
    use docintel_core::{char_slice, TextSource};

    fn page(n: u32, t: &str) -> PageText {
        PageText {
            page_no: n,
            width_pt: 595.0,
            height_pt: 842.0,
            text: t.to_string(),
            boxes: vec![None; t.chars().count()],
            source: TextSource::PlainText,
            ocr_confidence: None,
        }
    }

    fn assert_exact(p: &PageText, chunks: &[Chunk]) {
        let mut prev_end = 0;
        for c in chunks.iter().filter(|c| c.page_no == p.page_no) {
            assert_eq!(
                c.text,
                char_slice(&p.text, c.page_char_start, c.page_char_end)
            );
            assert!(c.page_char_start >= prev_end, "overlap/out of order");
            assert!(c.page_char_start < c.page_char_end);
            assert_eq!(c.text.trim(), c.text);
            prev_end = c.page_char_end;
        }
    }

    #[test]
    fn chunk_text_equals_page_slice() {
        let p = page(1, "  Alpha beta.\n\nGamma delta.  ");
        let chunks = chunk_pages("d", std::slice::from_ref(&p));
        assert!(!chunks.is_empty());
        for c in &chunks {
            assert_eq!(
                c.text,
                char_slice(&p.text, c.page_char_start, c.page_char_end)
            );
            assert!(!c.text.starts_with(' '));
        }
        assert_exact(&p, &chunks);
    }

    #[test]
    fn exact_offsets_with_multibyte_chars() {
        let p = page(1, " Ärger über Öl. ".repeat(500).as_str());
        let chunks = chunk_pages("d", std::slice::from_ref(&p));
        assert!(chunks.len() > 1);
        assert_exact(&p, &chunks);
    }

    #[test]
    fn never_crosses_pages() {
        let p1 = page(1, &"one two three. ".repeat(300));
        let p2 = page(2, "Second page text.");
        let chunks = chunk_pages("d", &[p1.clone(), p2.clone()]);
        assert!(chunks.iter().any(|c| c.page_no == 1));
        let on2: Vec<_> = chunks.iter().filter(|c| c.page_no == 2).collect();
        assert_eq!(on2.len(), 1);
        assert_eq!(on2[0].seq, 0);
        assert_eq!(on2[0].text, "Second page text.");
        let on1: Vec<u32> = chunks
            .iter()
            .filter(|c| c.page_no == 1)
            .map(|c| c.seq)
            .collect();
        assert_eq!(on1, (0..on1.len() as u32).collect::<Vec<_>>());
        assert_exact(&p1, &chunks);
        assert_exact(&p2, &chunks);
    }

    #[test]
    fn long_paragraph_is_split_under_max() {
        let t = "Wort. ".repeat(1000);
        let p = page(1, &t);
        let chunks = chunk_pages("d", std::slice::from_ref(&p));
        assert!(chunks.len() > 1);
        assert!(chunks
            .iter()
            .all(|c| c.text.split_whitespace().count() <= MAX_WORDS));
        assert_exact(&p, &chunks);
    }

    #[test]
    fn long_paragraph_without_sentences_split_at_words() {
        let p = page(1, &"wort ".repeat(1000));
        let chunks = chunk_pages("d", std::slice::from_ref(&p));
        assert!(chunks
            .iter()
            .all(|c| c.text.split_whitespace().count() <= MAX_WORDS));
        assert_eq!(chunks[0].text.split_whitespace().count(), TARGET_WORDS);
        assert_exact(&p, &chunks);
    }

    #[test]
    fn small_paragraphs_accumulate() {
        let para = "word ".repeat(100);
        let t = format!("{para}\n\n{para}\n\n{para}\n\n{para}");
        let p = page(1, &t);
        let chunks = chunk_pages("d", std::slice::from_ref(&p));
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].text.split_whitespace().count(), 300);
        assert_exact(&p, &chunks);
    }

    #[test]
    fn covers_all_words() {
        let t = format!(
            "Intro line.\nNext Sentence here.\n\n{}\n\n{}",
            "Satz eins zwei. ".repeat(250),
            "tail ".repeat(50)
        );
        let p = page(1, &t);
        let chunks = chunk_pages("d", std::slice::from_ref(&p));
        let n: usize = chunks
            .iter()
            .map(|c| c.text.split_whitespace().count())
            .sum();
        assert_eq!(n, t.split_whitespace().count());
        assert_exact(&p, &chunks);
    }

    #[test]
    fn empty_page_no_chunks() {
        assert!(chunk_pages("d", &[page(1, ""), page(2, "  \n\n ")]).is_empty());
    }

    #[test]
    fn ids() {
        let chunks = chunk_pages("d", &[page(1, "Hello world.")]);
        assert_eq!(chunks[0].id, "d:1:0");
        assert_eq!(chunks[0].doc_id, "d");
    }
}
