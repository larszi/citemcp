//! docintel-index: Tantivy full-text search with per-language analyzers and exact match spans.

pub mod analyzers;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

use anyhow::Context;
use docintel_core::Chunk;
use tantivy::collector::TopDocs;
use tantivy::directory::MmapDirectory;
use tantivy::query::{BooleanQuery, Occur, Query, QueryParser, RegexQuery};
use tantivy::schema::{
    Field, IndexRecordOption, Schema, TextFieldIndexing, TextOptions, Value, STORED, STRING,
};
use tantivy::{DocAddress, Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, Term};

pub use analyzers::{analyzer_for, register_all, LANG_FIELDS};

const RRF_K: f32 = 60.0;
const WRITER_HEAP: usize = 50_000_000;

/// A chunk to index together with its document path and analyzer name.
pub struct IndexedChunk<'a> {
    pub chunk: &'a Chunk,
    pub path: &'a str,
    /// Analyzer / field name, e.g. `"text_en"`; unknown names use `text_fallback`.
    pub lang: &'a str,
}

/// A search hit.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub chunk_id: String,
    pub doc_id: String,
    /// Reciprocal-rank-fused score.
    pub score: f32,
    /// Char offsets `[start, end)` of matched tokens within the chunk text; sorted, merged.
    pub spans: Vec<(usize, usize)>,
}

struct Fields {
    chunk_id: Field,
    doc_id: Field,
    path: Field,
    lang: Field,
    text: Field,
    texts: Vec<Field>,
}

pub struct SearchIndex {
    index: Index,
    reader: IndexReader,
    writer: Mutex<IndexWriter>,
    f: Fields,
}

fn build_schema() -> Schema {
    let mut b = Schema::builder();
    b.add_text_field("chunk_id", STRING | STORED);
    b.add_text_field("doc_id", STRING | STORED);
    b.add_text_field("path", STRING | STORED);
    b.add_text_field("lang", STRING | STORED);
    b.add_text_field("text", STORED);
    for name in LANG_FIELDS {
        let opts = TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(name)
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        );
        b.add_text_field(name, opts);
    }
    b.build()
}

fn regex_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn get_str(doc: &TantivyDocument, f: Field) -> String {
    doc.get_first(f)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

impl SearchIndex {
    pub fn open_or_create(dir: &Path) -> anyhow::Result<Self> {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        let index = Index::open_or_create(MmapDirectory::open(dir)?, build_schema())?;
        register_all(&index);
        let schema = index.schema();
        let field = |n: &str| schema.get_field(n);
        let f = Fields {
            chunk_id: field("chunk_id")?,
            doc_id: field("doc_id")?,
            path: field("path")?,
            lang: field("lang")?,
            text: field("text")?,
            texts: LANG_FIELDS
                .iter()
                .map(|n| field(n))
                .collect::<Result<_, _>>()?,
        };
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()?;
        let writer = index.writer(WRITER_HEAP)?;
        Ok(Self {
            index,
            reader,
            writer: Mutex::new(writer),
            f,
        })
    }

    fn commit(&self, writer: &mut IndexWriter) -> anyhow::Result<()> {
        writer.commit()?;
        self.reader.reload()?;
        Ok(())
    }

    pub fn replace_document(&self, doc_id: &str, chunks: &[IndexedChunk]) -> anyhow::Result<()> {
        let mut w = self
            .writer
            .lock()
            .map_err(|_| anyhow::anyhow!("writer poisoned"))?;
        w.delete_term(Term::from_field_text(self.f.doc_id, doc_id));
        let schema = self.index.schema();
        for c in chunks {
            let lang = analyzers::normalize(c.lang);
            let mut d = TantivyDocument::default();
            d.add_text(self.f.chunk_id, &c.chunk.id);
            d.add_text(self.f.doc_id, doc_id);
            d.add_text(self.f.path, c.path);
            d.add_text(self.f.lang, lang);
            d.add_text(self.f.text, &c.chunk.text);
            d.add_text(schema.get_field(lang)?, &c.chunk.text);
            w.add_document(d)?;
        }
        self.commit(&mut w)
    }

    pub fn delete_document(&self, doc_id: &str) -> anyhow::Result<()> {
        let mut w = self
            .writer
            .lock()
            .map_err(|_| anyhow::anyhow!("writer poisoned"))?;
        w.delete_term(Term::from_field_text(self.f.doc_id, doc_id));
        self.commit(&mut w)
    }

    pub fn num_chunks(&self) -> u64 {
        self.reader.searcher().num_docs()
    }

    pub fn search(
        &self,
        queries: &[String],
        limit: usize,
        offset: usize,
        path_prefix: Option<&str>,
    ) -> anyhow::Result<Vec<Hit>> {
        let searcher = self.reader.searcher();
        // Disjunction (OR) is the QueryParser default; `set_conjunction_by_default()`
        // takes no argument in tantivy 0.27, so it is simply not called.
        let parser = QueryParser::for_index(&self.index, self.f.texts.clone());
        let path_q: Option<Box<dyn Query>> = match path_prefix {
            Some(p) => Some(Box::new(RegexQuery::from_pattern(
                &format!("{}.*", regex_escape(p)),
                self.f.path,
            )?)),
            None => None,
        };

        let mut fused: HashMap<DocAddress, f32> = HashMap::new();
        let mut terms: HashMap<Field, HashSet<String>> = HashMap::new();
        for q in queries {
            let text_q = match parser.parse_query(q) {
                Ok(q) => q,
                Err(_) => parser.parse_query_lenient(q).0,
            };
            text_q.query_terms(&mut |t, _| {
                if let Some(s) = t.value().as_str() {
                    terms.entry(t.field()).or_default().insert(s.to_string());
                }
            });
            let query: Box<dyn Query> = match &path_q {
                Some(pq) => Box::new(BooleanQuery::new(vec![
                    (Occur::Must, text_q),
                    (Occur::Must, pq.box_clone()),
                ])),
                None => text_q,
            };
            let top = searcher.search(
                &query,
                &TopDocs::with_limit((limit + offset).max(1)).order_by_score(),
            )?;
            for (rank, (_, addr)) in top.into_iter().enumerate() {
                *fused.entry(addr).or_default() += 1.0 / (RRF_K + (rank + 1) as f32);
            }
        }

        let mut ranked: Vec<(DocAddress, f32)> = fused.into_iter().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let schema = self.index.schema();
        ranked
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(addr, score)| {
                let doc: TantivyDocument = searcher.doc(addr)?;
                let text = get_str(&doc, self.f.text);
                let lang_field =
                    schema.get_field(analyzers::normalize(&get_str(&doc, self.f.lang)))?;
                let spans = match terms.get(&lang_field) {
                    Some(set) => self.spans(lang_field, &text, set)?,
                    None => Vec::new(),
                };
                Ok(Hit {
                    chunk_id: get_str(&doc, self.f.chunk_id),
                    doc_id: get_str(&doc, self.f.doc_id),
                    score,
                    spans,
                })
            })
            .collect()
    }

    fn spans(
        &self,
        field: Field,
        text: &str,
        terms: &HashSet<String>,
    ) -> anyhow::Result<Vec<(usize, usize)>> {
        let mut analyzer = self.index.tokenizer_for_field(field)?;
        let mut stream = analyzer.token_stream(text);
        let mut bytes = Vec::new();
        while let Some(tok) = stream.next() {
            if terms.contains(&tok.text) {
                bytes.push((tok.offset_from, tok.offset_to));
            }
        }
        bytes.sort_unstable();
        let to_char = |b: usize| text[..b].chars().count();
        let mut out: Vec<(usize, usize, usize)> = Vec::new(); // (char_start, char_end, byte_end)
        for (bs, be) in bytes {
            if let Some(last) = out.last_mut() {
                if bs >= last.2 && text[last.2..bs].chars().all(|c| !c.is_alphanumeric()) {
                    last.1 = last.1.max(to_char(be));
                    last.2 = last.2.max(be);
                    continue;
                }
            }
            out.push((to_char(bs), to_char(be), be));
        }
        Ok(out.into_iter().map(|(s, e, _)| (s, e)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(doc: &str, seq: u32, text: &str) -> Chunk {
        Chunk {
            id: docintel_core::chunk_id(doc, 1, seq),
            doc_id: doc.into(),
            page_no: 1,
            seq,
            page_char_start: 0,
            page_char_end: text.chars().count(),
            text: text.into(),
        }
    }

    fn idx() -> (tempfile::TempDir, SearchIndex) {
        let d = tempfile::tempdir().unwrap();
        let i = SearchIndex::open_or_create(d.path()).unwrap();
        (d, i)
    }

    fn add(i: &SearchIndex, doc: &str, path: &str, lang: &str, texts: &[&str]) {
        let chunks: Vec<Chunk> = texts
            .iter()
            .enumerate()
            .map(|(n, t)| chunk(doc, n as u32, t))
            .collect();
        let ic: Vec<IndexedChunk> = chunks
            .iter()
            .map(|c| IndexedChunk {
                chunk: c,
                path,
                lang,
            })
            .collect();
        i.replace_document(doc, &ic).unwrap();
    }

    fn q(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn span_text(t: &str, (s, e): (usize, usize)) -> String {
        t.chars().skip(s).take(e - s).collect()
    }

    #[test]
    fn finds_stemmed_english() {
        let (_d, i) = idx();
        let t = "Liability for damages applies.";
        add(&i, "a", "/x/a.pdf", "text_en", &[t]);
        let hits = i.search(&q(&["damage"]), 10, 0, None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].doc_id, "a");
        assert_eq!(hits[0].spans.len(), 1);
        assert_eq!(span_text(t, hits[0].spans[0]), "damages");
    }

    #[test]
    fn finds_stemmed_german() {
        let (_d, i) = idx();
        let t = "Die Verträge wurden gekündigt.";
        add(&i, "a", "/x/a.pdf", "text_de", &[t]);
        let hits = i.search(&q(&["Vertrag"]), 10, 0, None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(span_text(t, hits[0].spans[0]), "Verträge");
    }

    #[test]
    fn multi_query_fuses_results() {
        let (_d, i) = idx();
        add(&i, "a", "/x/a.pdf", "text_en", &["apples are red"]);
        add(&i, "b", "/x/b.pdf", "text_en", &["bananas are yellow"]);
        let hits = i.search(&q(&["apple", "banana"]), 10, 0, None).unwrap();
        let mut ids: Vec<_> = hits.iter().map(|h| h.doc_id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["a", "b"]);
        assert!((hits[0].score - 1.0 / 61.0).abs() < 1e-6);
    }

    #[test]
    fn replace_document_removes_old_chunks() {
        let (_d, i) = idx();
        add(&i, "a", "/x/a.pdf", "text_en", &["old content", "more old"]);
        add(&i, "a", "/x/a.pdf", "text_en", &["new content"]);
        assert_eq!(i.num_chunks(), 1);
        assert!(i.search(&q(&["old"]), 10, 0, None).unwrap().is_empty());
        assert_eq!(i.search(&q(&["new"]), 10, 0, None).unwrap().len(), 1);
    }

    #[test]
    fn delete_document() {
        let (_d, i) = idx();
        add(&i, "a", "/x/a.pdf", "text_en", &["contract"]);
        add(&i, "b", "/x/b.pdf", "text_en", &["contract"]);
        i.delete_document("a").unwrap();
        assert_eq!(i.num_chunks(), 1);
        let hits = i.search(&q(&["contract"]), 10, 0, None).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].doc_id, "b");
    }

    #[test]
    fn path_prefix_filter() {
        let (_d, i) = idx();
        add(&i, "a", "/docs/a+b (1).pdf", "text_en", &["contract"]);
        add(&i, "b", "/other/b.pdf", "text_en", &["contract"]);
        let hits = i
            .search(&q(&["contract"]), 10, 0, Some("/docs/a+b ("))
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].doc_id, "a");
    }

    #[test]
    fn garbage_query_does_not_error() {
        let (_d, i) = idx();
        add(&i, "a", "/x/a.pdf", "text_en", &["contract"]);
        assert!(i.search(&q(&["AND ((("]), 10, 0, None).is_ok());
    }

    #[test]
    fn spans_are_char_offsets() {
        let (_d, i) = idx();
        add(&i, "a", "/x/a.pdf", "text_en", &["ÄÖÜ damages"]);
        let hits = i.search(&q(&["damages"]), 10, 0, None).unwrap();
        assert_eq!(hits[0].spans, vec![(4, 11)]);
    }

    #[test]
    fn adjacent_spans_merge_and_offset_applies() {
        let (_d, i) = idx();
        let t = "breach of contract, breach! other words";
        add(&i, "a", "/x/a.pdf", "text_en", &[t, "breach elsewhere"]);
        let hits = i.search(&q(&["breach contract"]), 10, 0, None).unwrap();
        let h = hits.iter().find(|h| h.chunk_id == "a:1:0").unwrap();
        assert_eq!(h.spans, vec![(0, 6), (10, 26)]);
        assert_eq!(i.search(&q(&["breach"]), 10, 1, None).unwrap().len(), 1);
    }

    #[test]
    fn is_send_sync() {
        fn ok<T: Send + Sync>() {}
        ok::<SearchIndex>();
    }
}
