CREATE TABLE IF NOT EXISTS documents (
  id TEXT PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  hash TEXT NOT NULL,
  size INTEGER,
  mtime INTEGER,
  status TEXT NOT NULL,
  error TEXT,
  lang TEXT,
  title TEXT,
  author TEXT,
  year INTEGER,
  page_count INTEGER NOT NULL DEFAULT 0,
  ocr_page_count INTEGER,
  index_version INTEGER
);
CREATE TABLE IF NOT EXISTS pages (
  doc_id TEXT NOT NULL,
  page_no INTEGER NOT NULL,
  width_pt REAL NOT NULL,
  height_pt REAL NOT NULL,
  source TEXT NOT NULL,
  ocr_confidence REAL,
  text TEXT NOT NULL,
  PRIMARY KEY (doc_id, page_no)
);
CREATE TABLE IF NOT EXISTS char_boxes (
  doc_id TEXT NOT NULL,
  page_no INTEGER NOT NULL,
  blob BLOB NOT NULL,
  PRIMARY KEY (doc_id, page_no)
);
CREATE TABLE IF NOT EXISTS chunks (
  id TEXT PRIMARY KEY,
  doc_id TEXT NOT NULL,
  page_no INTEGER NOT NULL,
  seq INTEGER NOT NULL,
  page_char_start INTEGER NOT NULL,
  page_char_end INTEGER NOT NULL,
  doc_char_start INTEGER,
  doc_char_end INTEGER,
  text TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS chunks_doc_order ON chunks (doc_id, page_no, seq);
