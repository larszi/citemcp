//! Per-language Tantivy analyzers (Latin-script stemmers only) plus a fallback.

use tantivy::tokenizer::{
    AsciiFoldingFilter, Language, LowerCaser, RemoveLongFilter, SimpleTokenizer, Stemmer,
    TextAnalyzer,
};
use whatlang::Lang;

/// Name of the analyzer/field used for languages without a stemmer.
pub const FALLBACK: &str = "text_fallback";

const STEMMED: &[(&str, Language)] = &[
    ("text_da", Language::Danish),
    ("text_nl", Language::Dutch),
    ("text_en", Language::English),
    ("text_fi", Language::Finnish),
    ("text_fr", Language::French),
    ("text_de", Language::German),
    ("text_hu", Language::Hungarian),
    ("text_it", Language::Italian),
    ("text_no", Language::Norwegian),
    ("text_pt", Language::Portuguese),
    ("text_ro", Language::Romanian),
    ("text_es", Language::Spanish),
    ("text_sv", Language::Swedish),
    ("text_tr", Language::Turkish),
];

/// All text field names (equal to analyzer names), including the fallback.
pub const LANG_FIELDS: &[&str] = &[
    "text_da", "text_nl", "text_en", "text_fi", "text_fr", "text_de", "text_hu", "text_it",
    "text_no", "text_pt", "text_ro", "text_es", "text_sv", "text_tr", FALLBACK,
];

/// Map a detected language to its analyzer/field name.
pub fn analyzer_for(lang: Lang) -> &'static str {
    match lang {
        Lang::Dan => "text_da",
        Lang::Nld => "text_nl",
        Lang::Eng => "text_en",
        Lang::Fin => "text_fi",
        Lang::Fra => "text_fr",
        Lang::Deu => "text_de",
        Lang::Hun => "text_hu",
        Lang::Ita => "text_it",
        Lang::Nob => "text_no",
        Lang::Por => "text_pt",
        Lang::Ron => "text_ro",
        Lang::Spa => "text_es",
        Lang::Swe => "text_sv",
        Lang::Tur => "text_tr",
        _ => FALLBACK,
    }
}

/// Resolve an arbitrary analyzer name to a known field name.
pub fn normalize(name: &str) -> &'static str {
    LANG_FIELDS
        .iter()
        .copied()
        .find(|f| *f == name)
        .unwrap_or(FALLBACK)
}

/// Register every analyzer in `LANG_FIELDS` on the index.
pub fn register_all(index: &tantivy::Index) {
    let tm = index.tokenizers();
    for (name, lang) in STEMMED {
        let a = TextAnalyzer::builder(SimpleTokenizer::default())
            .filter(RemoveLongFilter::limit(40))
            .filter(LowerCaser)
            .filter(AsciiFoldingFilter)
            .filter(Stemmer::new(*lang))
            .build();
        tm.register(name, a);
    }
    let fb = TextAnalyzer::builder(SimpleTokenizer::default())
        .filter(RemoveLongFilter::limit(40))
        .filter(LowerCaser)
        .filter(AsciiFoldingFilter)
        .build();
    tm.register(FALLBACK, fb);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping() {
        assert_eq!(analyzer_for(Lang::Deu), "text_de");
        assert_eq!(analyzer_for(Lang::Rus), FALLBACK);
        assert_eq!(normalize("xx"), FALLBACK);
        assert_eq!(STEMMED.len() + 1, LANG_FIELDS.len());
    }
}
