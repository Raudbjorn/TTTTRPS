# File Upload Ingestion

Complete import closure for the file-upload-to-searchable-content pipeline: a user adds a document, and it flows through extraction → classification → chunking → indexing → searchable content.

## Pipeline Overview

```
User adds document (PDF/EPUB/DOCX/image/layout JSON)
    |
    v
[1] MeilisearchPipeline.extract_to_raw()          ← pipeline/
    |-- Slug generation (deterministic from filename)
    |-- Provider dispatch:
    |     |-- Kreuzberg (local, fast)              ← extraction/
    |     |     |-- pdfium text extraction
    |     |     |-- Low-text detection (<5000 chars)
    |     |     \-- OCR fallback: incremental, per-page persistence
    |     |-- Claude vision API (scanned/complex)  ← extraction/ + oauth/
    |     \-- Layout JSON import (pre-extracted)   ← extraction/
    |-- Per-page RawDocument storage               ← wilysearch/
    |-- Library metadata tracking (status: processing → ready)
    \-- TTRPG metadata detection (game system, content category)
    |
    v
[2] MeilisearchPipeline.chunk_from_raw()           ← pipeline/
    |-- Fetch raw pages from <slug>-raw index
    |-- ClassificationContext initialization       ← classification/
    |     |-- TTRPGClassifier (element type tagging)
    |     |-- ContentModeClassifier (crunch/fluff/example)
    |     |-- CrossReferenceExtractor (page/chapter refs)
    |     \-- DiceExtractor (dice notation)
    |-- Semantic chunking with overlap
    |     |-- Page accumulation with size limits
    |     |-- Split-point selection (paragraph > sentence > word > hard)
    |     \-- Provenance tracking (source_raw_ids per chunk)
    |-- ChunkedDocument enrichment
    |     |-- .with_ttrpg_metadata()  → game system, content category
    |     \-- .with_classification_context() → element type, content mode
    \-- Chunk storage in <slug> index              ← wilysearch/
    |
    v
[3] Searchable content
    Chunks with: content, source, page attribution,
    game_system, content_category, element_type, content_mode
```

## Subdirectories

### pipeline/ (8 files)

The orchestration layer — `MeilisearchPipeline` coordinates the two-phase workflow and holds the pipeline-adjacent types.

| File | Purpose |
|------|---------|
| `core/search_pipeline.rs` | `MeilisearchPipeline` — 1263-line orchestrator: `extract_to_raw()`, `chunk_from_raw()`, `ingest_two_phase()`, `import_layout_json()`, incremental OCR, Claude fallback |
| `ingestion/pipeline_models.rs` | `PipelineConfig`, `RawDocument`, `ChunkedDocument`, `ClassificationContext`, `TTRPGMetadata`, `ExtractionResult`, `ChunkingResult` |
| `ingestion/slugs.rs` | `generate_source_slug()`, `slugify()`, `raw_index_name()`, `chunks_index_name()` — deterministic slug generation |
| `ingestion/hash.rs` | SHA-256 content hashing for deduplication |
| `ingestion/mod.rs` | Module root — re-exports all ingestion types |
| `core/search/models.rs` | `LibraryDocumentMetadata`, `SearchDocument` — metadata written to the library index |
| `core/search/config.rs` | `INDEX_LIBRARY_METADATA` and other index constants |
| `core/search/error.rs` | `SearchError` — unified error type for search/pipeline operations |

**Key methods on `MeilisearchPipeline`:**

| Method | Purpose |
|--------|---------|
| `extract_to_raw()` | Phase 1: file → raw pages in `<slug>-raw` index |
| `chunk_from_raw()` | Phase 2: raw pages → semantic chunks in `<slug>` index |
| `ingest_two_phase()` | Convenience: both phases in sequence |
| `import_layout_json()` | Import pre-extracted Anthropic-format layout JSON |
| `extract_to_raw_incremental()` | Resumable OCR with per-page persistence |
| `extract_to_raw_with_claude()` | Claude vision extraction with auth check + kreuzberg fallback |
| `create_chunks_with_provenance()` | Chunking with page-to-chunk attribution |

### extraction/ (9 files)

Document extraction backends — getting text out of binary formats.

| File | Purpose |
|------|---------|
| `kreuzberg_extractor.rs` | `DocumentExtractor` — pdfium extraction, Tesseract OCR fallback, wave-based incremental extraction |
| `claude_extractor.rs` | `ClaudeDocumentExtractor<S: TokenStorage>` — Claude vision API, parallel page extraction via pdftoppm |
| `extraction_settings.rs` | `ExtractionSettings`, `TextExtractionProvider` (Kreuzberg/Claude), `OcrBackend`, format support |
| `markdown_parser.rs` | `MarkdownPageParser` — converts extracted content to structured Markdown with page boundaries |
| `layout_json.rs` | `LayoutDocument` — parses Anthropic-format layout JSON for pre-extracted documents |
| `layout/mod.rs` | Layout analysis module root |
| `layout/column_detector.rs` | `ColumnDetector` — multi-column layout identification |
| `layout/region_detector.rs` | `RegionDetector` — text region classification (body, header, sidebar, callout) |
| `layout/table_extractor.rs` | `TableExtractor` — tabular data extraction with row/column structure |

**Extraction decision tree (in search_pipeline.rs):**
```
TextExtractionProvider::Claude?
  yes → try Claude vision → fallback to kreuzberg if not authenticated
  no  → kreuzberg text_check_only()
            → ≥5000 chars? → fast path (store extracted pages)
            → <5000 chars? → incremental OCR (per-page, resumable)
```

### classification/ (17 files)

TTRPG content classification — tags chunks with game-specific metadata during the chunking phase.

| File | Purpose |
|------|---------|
| `ttrpg/classifier.rs` | `TTRPGClassifier` — tags text as StatBlock, RandomTable, Spell, ReadAloudText, etc. |
| `ttrpg/content_mode.rs` | `ContentModeClassifier` — Crunch (rules) vs Fluff (narrative) vs Example |
| `ttrpg/game_detector.rs` | `detect_game_system()` — identifies D&D 5e, PF2e, CoC, etc. from vocabulary patterns |
| `ttrpg/stat_block.rs` | `StatBlockParser` — creature stat blocks → structured data |
| `ttrpg/random_table.rs` | `RandomTableParser` — roll tables → structured entries |
| `ttrpg/attribute_extractor.rs` | `AttributeExtractor` — damage types, conditions, alignments with confidence |
| `ttrpg/boundary_scorer.rs` | `BoundaryScorer` — scores split points for chunking quality |
| `ttrpg/cross_reference.rs` | `CrossReferenceExtractor` — page/chapter/table reference detection |
| `ttrpg/dice_extractor.rs` | `DiceExtractor` — dice notation parsing (2d6+3, DC 15) |
| `ttrpg/mod.rs` | Module root with re-exports |
| `ttrpg/vocabulary/` | 7 files: term lists, game vocabularies, detection, query expansion, patterns, config |

**Classification is wired into the pipeline via `ClassificationContext`** (defined in `pipeline_models.rs`):
```rust
pub struct ClassificationContext {
    pub classifier: TTRPGClassifier,
    pub mode_classifier: ContentModeClassifier,
    pub cross_ref_extractor: CrossReferenceExtractor,
    pub dice_extractor: DiceExtractor,
}
```
Created once per pipeline run, reused across all chunks (regex patterns compiled once).

### wilysearch/ (46 files)

The embedded search engine that stores and retrieves ingested content. This is the storage target — where extracted, classified, chunked content ends up.

| Layer | Files | Purpose |
|-------|------:|---------|
| `engine/` | 8 | `Engine` struct + trait implementations (documents, indexes, search, settings, system) |
| `core/index/` | 8 | `Index` struct — document CRUD, search, hybrid search, vector ops, facets, settings |
| `core/meilisearch/` | 3 | `Meilisearch` — multi-index coordinator, maintenance, federation |
| `core/rag/` | 6 | RAG pipeline: retriever/embedder/reranker/generator traits, RRF fusion, pipeline orchestration |
| `core/preprocessing/` | 9 | Query preprocessing: typo correction (SymSpell), synonym expansion, FTS query building, TTRPG defaults |
| `core/vector/` | 2 | `VectorStore` trait + SurrealDB implementation |
| `core/` | 4 | Error types, settings, search types, module root |
| Top-level | 6 | Module root, config, error, traits, types (the public API surface) |

**What the pipeline uses from wilysearch:**
- `Engine` — the main entry point
- `traits::{Documents, Indexes, Search, SettingsApi}` — CRUD operations
- `types::{AddDocumentsQuery, CreateIndexRequest, SearchRequest, Settings}` — request types
- `error::Error` — error type

### oauth/ (23 files)

OAuth 2.0 PKCE authentication for the Claude document extractor. This is a transitive dependency — `claude_extractor.rs` imports `ClaudeClient` and `FileTokenStorage` from this tree.

| Layer | Files | Purpose |
|-------|------:|---------|
| `claude/` | 6 | Claude-specific OAuth client, auth flow, models, error, transform |
| `storage/` | 5 | `TokenStorage` trait + file, memory, keyring, callback backends |
| `auth/` | 5 | Generic OAuth framework: config, PKCE, flow state machine |
| `providers/` | 2 | Provider registration (Claude variant only — Gemini/Copilot not needed here) |
| Top-level | 5 | Module root, token types, error, high-level client, callback server |

## Import Graph

```
search_pipeline.rs (ORCHESTRATOR)
  |
  |-- ingestion/pipeline_models.rs ──→ ttrpg/{classifier,content_mode,cross_reference,dice_extractor}
  |     (ClassificationContext)         └──→ ttrpg/{stat_block,random_table,attribute_extractor,game_detector}
  |                                          └──→ ttrpg/vocabulary/* (6 modules)
  |
  |-- ingestion/kreuzberg_extractor.rs
  |     |-- extraction_settings.rs  (leaf)
  |     \-- markdown_parser.rs      (leaf)
  |
  |-- ingestion/claude_extractor.rs
  |     |-- kreuzberg_extractor.rs  (ExtractedContent, Page)
  |     \-- oauth/claude/*  ──→ oauth/{storage,auth,providers,token,error,client,callback_server}
  |
  |-- ingestion/layout_json.rs ──→ kreuzberg_extractor.rs (Page type)
  |
  |-- ingestion/slugs.rs           (leaf)
  |-- ingestion/hash.rs            (leaf)
  |
  |-- core/search/models.rs        (leaf — LibraryDocumentMetadata)
  |-- core/search/config.rs        (leaf — INDEX_LIBRARY_METADATA)
  |-- core/search/error.rs         (leaf — SearchError)
  |
  \-- core/wilysearch/engine::Engine
        |-- wilysearch/traits.rs, types.rs, error.rs
        \-- wilysearch/core/* (self-contained 45-file tree)
```

## Resumability & Fault Tolerance

The pipeline has several defensive design choices:

1. **Fail-fast index creation** — Both raw and chunks indexes are created BEFORE expensive extraction starts. If index creation fails, no CPU time is wasted on OCR.

2. **Incremental OCR** — For scanned PDFs, pages are written to the search engine one wave at a time. If interrupted (crash, kill), the next run queries for the highest existing page number and resumes from there.

3. **Library metadata tracking** — Each document gets a metadata entry with `status: "processing"` immediately, updated to `status: "ready"` on completion. The TUI can show documents in-progress.

4. **Provider fallback** — Claude extraction checks authentication first; if not authenticated, falls silently back to kreuzberg + OCR.

5. **Wave-based concurrency** — OCR processes pages in waves sized to `cpu_count / 2` (clamped to 2-8), overridable via `TTRPG_OCR_CONCURRENCY` env var.

## File Count Summary

| Subdir | Files | Layer |
|--------|------:|-------|
| `pipeline/` | 8 | Orchestration + types |
| `extraction/` | 9 | Document extraction |
| `classification/` | 17 | TTRPG content tagging |
| `wilysearch/` | 46 | Search engine / storage |
| `oauth/` | 23 | Claude API authentication |
| **Total** | **103** | |
