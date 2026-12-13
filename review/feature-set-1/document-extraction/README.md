# Document Extraction

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| File upload / ingestion endpoint | Gap | Only a text-only `/ingest` stub; no PDF/EPUB/DOCX/image support |

## What TTTTRPS Has Instead

A complete multi-format document extraction pipeline supporting PDF, EPUB, DOCX, and images with automatic OCR fallback:

### Two Extraction Backends

1. **Kreuzberg Extractor** (`kreuzberg_extractor.rs`) — Fast local extraction using the `kreuzberg` crate with bundled pdfium. Handles native PDFs, EPUB, DOCX, and other text-bearing formats. Falls back to Tesseract OCR for scanned documents.

2. **Claude Document Extractor** (`claude_extractor.rs`) — LLM-powered extraction via Claude's vision API. Handles complex layouts, handwritten annotations, and degraded scans that defeat traditional OCR. Supports parallel page-by-page extraction via pdftoppm rendering to PNG.

### Layout Analysis

The `layout/` module provides structural analysis of extracted content:
- **ColumnDetector** — Identifies multi-column layouts
- **RegionDetector** — Detects text regions, headers, sidebars, callout boxes
- **TableExtractor** — Extracts tabular data with row/column structure

### Supporting Infrastructure

- **ExtractionSettings** — Configuration for OCR backend selection, page limits, quality thresholds
- **MarkdownPageParser** — Converts extracted content into structured Markdown with page boundaries
- **ContentHash** (`hash.rs`) — SHA-256 deduplication of ingested content
- **Slugs** (`slugs.rs`) — URL-safe slug generation for library items

## Key Files (11)

| File | Purpose |
|------|---------|
| `kreuzberg_extractor.rs` | `DocumentExtractor` — local extraction with pdfium + Tesseract OCR fallback |
| `claude_extractor.rs` | `ClaudeDocumentExtractor<S>` — Claude vision API extraction with parallel page processing |
| `extraction_settings.rs` | `ExtractionSettings`, `OcrBackend` — extraction configuration |
| `markdown_parser.rs` | `MarkdownPageParser` — structured Markdown output |
| `hash.rs` | Content SHA-256 hashing for deduplication |
| `slugs.rs` | URL-safe slug generation |
| `pipeline_models.rs` | Pipeline intermediate types (not included — in chunking/) |
| `layout/mod.rs` | Layout analysis module root |
| `layout/column_detector.rs` | Multi-column layout detection |
| `layout/region_detector.rs` | Text region classification |
| `layout/table_extractor.rs` | Tabular data extraction |
| `layout_json.rs` | JSON serialization for layout analysis results |

## How It Differs From BONES

BONES has a `/ingest` FastAPI endpoint that accepts text-only input. TTTTRPS has:
- **Binary document handling**: PDF pages rendered, base64-encoded, sent to vision API
- **Format detection**: Automatic format identification and backend selection
- **OCR fallback**: kreuzberg → Tesseract → Claude vision (escalating capability)
- **Layout analysis**: Column, region, and table detection for complex documents
- **Deduplication**: SHA-256 content hashing prevents re-ingesting identical documents
- **Progress callbacks**: Extraction progress reported to TUI during large document processing
