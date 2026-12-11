# How CiteMCP works

## Why not just upload the PDFs to the AI?

That works for one or two documents. It breaks down for real collections:

| Uploading PDFs into the chat | CiteMCP |
|---|---|
| A context window holds a few hundred pages at most; 200 papers or a set of EU laws are tens of thousands of pages | Indexes the whole folder once; the assistant only pulls in the passages it needs |
| Long contexts get expensive and slow, and models overlook details in the middle | Each search returns a handful of relevant passages, so the assistant reads less and focuses better |
| Upload again for every chat, every tool, every colleague | Index once, use from any MCP client; restarts only re-index changed files |
| The model paraphrases from memory of the upload; page numbers are often guessed | Every quote is cut from the stored text and mapped to file, page and character range |
| Documents go to a cloud service | Everything stays on your machine |

Real example: 65 PDFs of EU and BSI documents on NIS-2 (German and English, from
one-pagers to a 310-page document, about 1,600 pages in total) → about 2,500 searchable
passages, indexed in about a minute on a laptop. A search over all of them took about
3 ms on the server.

## How it works

CiteMCP does the work an AI assistant cannot do on its own: turning a pile of PDFs into
a searchable, position-accurate index.

```text
 your folder
   │ 1. scan      find PDFs/.txt/.md, hash them, skip unchanged files
   │ 2. extract   text + a box for every character on every page (pdfium)
   │ 3. detect    language per document → matching stemming (de, en, fr, …)
   │ 4. chunk     split into passages of ~300 words that never cross a page
   │ 5. store     SQLite: page text, character boxes, passage offsets
   │ 6. index     Tantivy full-text index (BM25), one field per language
   ▼
 AI assistant ◀── MCP ── search · read · verify
```

1. **Scan.** Walks the folder, hashes each file and compares it with the index. New
   and changed files are processed, deleted ones removed, unchanged ones skipped. A
   broken or encrypted PDF is marked as failed; the rest of the folder still gets indexed.
2. **Extract.** Reads the text layer of every page together with the position of
   every single character. This is what makes exact citations possible later.
3. **Detect language.** "Verträge" should match "Vertrag", and "damages" should match
   "damage". Each document gets the stemming for its language.
4. **Chunk.** Long documents are split into passages along paragraph boundaries. A
   passage never spans two pages, so every hit has exactly one page number.
5. **Store.** Page text, character boxes and passage offsets go into a local SQLite
   database, the single source of truth for positions.
6. **Index.** Passages go into a Tantivy full-text index, the same ranking (BM25) used
   by Elasticsearch and Lucene, embedded so there is no server to run.

When the assistant searches, CiteMCP runs every phrasing it sends, merges the rankings,
finds the matched words inside each passage, and maps them back through the store to
**page, character range and boxes on the page**. The quote in the answer is cut from
the original text, not generated.

## Tools

| Tool | What it does |
|---|---|
| `search` | Keyword search with several phrasings at once (synonyms, abbreviations, translations) |
| `get_chunk` | A passage plus its neighbours for context |
| `get_text` | Exact text for a page and character range — to verify a quote |
| `get_page_text` | Full text of one page |
| `list_documents` | Indexed files with status, language and page count |
| `index_status` | Indexing progress |

## Limitations & roadmap

| Status | |
|---|---|
| ✅ | Digital PDFs, `.txt`, `.md`; exact citations; HTTP + stdio; API key |
| 🚧 | OCR for scanned PDFs |
| 🚧 | Figures and page images (`get_figure`, `get_page_image`) |
| 🚧 | `verify_quote`, `find_exact`, `suggest_terms`, outlines, related passages |
| 🚧 | Folder watching (today: changes are picked up on restart) |

Search is keyword-based (BM25): it matches words, not meaning. The assistant
compensates by searching with several phrasings. The API key is a single shared token;
put a TLS reverse proxy in front for remote use.
