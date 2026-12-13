# Claude Vision Document Extraction

Complete import closure for the Claude API-based document extraction path: sending a scanned/image-only PDF to the Anthropic Messages API as base64 and getting back structured text. This is the high-quality extraction fallback for documents where kreuzberg + Tesseract OCR produces poor results.

## End-to-End Flow

```
User adds a PDF (scanned, image-only, or complex layout)
    |
    v
[1] Pipeline selects extraction provider            <- pipeline/
    |-- PipelineConfig.extraction_settings.text_extraction_provider
    |     == TextExtractionProvider::Claude
    |
    v
[2] extract_to_raw_with_claude()                    <- pipeline/search_pipeline.rs
    |-- ClaudeDocumentExtractor::is_supported(path)?  (pdf/png/jpg/gif/webp)
    |-- ClaudeDocumentExtractor::new()               <- extractor/
    |     |-- FileTokenStorage::app_data_path()      <- oauth-infra/storage/
    |     |     (~/.local/share/ttrpg-assistant/oauth-tokens.json)
    |     \-- ClaudeClient::builder().with_storage(s).build()
    |-- extractor.is_authenticated()?
    |     |-- yes -> proceed with Claude
    |     \-- no  -> silent fallback to kreuzberg + OCR
    |
    v
[3] extractor.extract(path, progress_callback)      <- extractor/
    |-- Read file bytes
    |-- Check file size vs threshold (10MB)
    |     |-- >10MB PDF -> extract_pages_parallel()
    |     \-- <=10MB    -> extract_whole_document()
    |
    v
[3a] extract_whole_document()  (small files)
    |-- Base64-encode entire file
    |-- client.messages()
    |     .model("claude-sonnet-4-20250514")
    |     .max_tokens(8192)
    |     .temperature(0.0)
    |     .system(EXTRACTION_SYSTEM_PROMPT)
    |     .pdf_message(&base64, "Extract all text...")
    |     .send()                                    <- oauth-client/client.rs
    |-- response.text() -> single Page
    |
    v
[3b] extract_pages_parallel()  (large PDFs)
    |-- pdfinfo -> get total page count
    |-- pdftoppm -png -r 150 -> render all pages to temp PNG files
    |-- Process in batches of `concurrency` (1-8, default 2)
    |     |-- For each page:
    |     |     Base64-encode PNG
    |     |     client.messages()
    |     |       .image_message(&base64, "image/png", prompt)
    |     |       .send()
    |     |-- Await all responses in batch
    |     |-- Collect Page{page_number, content} for each
    |-- Sort pages by number
    |-- Join content with \n\n
    |
    v
[4] Returns ExtractedContent                        <- extractor/kreuzberg_extractor.rs
    { source_path, content, page_count, pages, char_count, mime_type }
    |
    v
[5] Pipeline stores raw pages                       <- pipeline/search_pipeline.rs
    |-- Each page -> RawDocument in "<slug>-raw" index
    |-- TTRPGMetadata::extract() for game system detection
    |-- LibraryDocumentMetadata with status="ready"
```

## Subdirectories

### extractor/ (4 files)

The Claude vision extractor and the shared types it produces.

| File | Purpose |
|------|---------|
| `claude_extractor.rs` | `ClaudeDocumentExtractor<S: TokenStorage>` (716 lines) -- two extraction strategies: whole-document (base64 PDF via `.pdf_message()`) and parallel page-by-page (pdftoppm -> PNG -> `.image_message()`). Config for model, max_tokens, temperature. Progress callbacks. |
| `kreuzberg_extractor.rs` | `ExtractedContent` and `Page` structs -- the output types that Claude extraction produces. Also `DocumentExtractor` (the kreuzberg/pdfium/OCR path used as fallback). |
| `extraction_settings.rs` | `TextExtractionProvider` enum (`Kreuzberg` / `Claude`), `ExtractionSettings`, `OcrBackend` -- the config that selects which extractor the pipeline uses. |
| `markdown_parser.rs` | `MarkdownPageParser` -- transitive dependency of kreuzberg_extractor, converts extracted content to structured Markdown with page boundaries. |

**Two extraction strategies:**

| Strategy | Trigger | Method | API Call |
|----------|---------|--------|----------|
| Whole document | File <= 10MB | `extract_whole_document()` | `.pdf_message(base64, prompt)` -- sends entire PDF as base64 |
| Parallel pages | File > 10MB | `extract_pages_parallel()` | `.image_message(base64_png, "image/png", prompt)` per page via pdftoppm |

**System prompt** (`EXTRACTION_SYSTEM_PROMPT`):
- Extract ALL visible text, preserve structure
- Multi-column: column by column
- Preserve headers, lists, tables
- No commentary or summarization
- Mark unclear sections with `[unclear]`
- Transcribe handwritten text best-effort

### pipeline/ (7 files)

The orchestration layer that dispatches to Claude extraction and stores the results.

| File | Purpose |
|------|---------|
| `search_pipeline.rs` | `MeilisearchPipeline` (1263 lines) -- `extract_to_raw_with_claude()` method checks authentication, falls back to kreuzberg if unauthenticated, otherwise delegates to `ClaudeDocumentExtractor`. Also contains `store_extracted_content()` shared helper. |
| `pipeline_models.rs` | `PipelineConfig`, `RawDocument`, `ChunkedDocument`, `ExtractionResult`, `TTRPGMetadata` -- the DTOs used throughout the pipeline. |
| `slugs.rs` | `generate_source_slug()`, `raw_index_name()`, `chunks_index_name()` -- deterministic slug generation for index naming. |
| `hash.rs` | SHA-256 content hashing for deduplication. |
| `search/models.rs` | `LibraryDocumentMetadata` -- the metadata entry written to track document status. |
| `search/config.rs` | `INDEX_LIBRARY_METADATA` and other index name constants. |
| `search/error.rs` | `SearchError` -- unified error type used by the pipeline. |

**Claude extraction decision tree in `extract_to_raw()`:**
```
TextExtractionProvider::Claude?
  yes -> extract_to_raw_with_claude()
           -> is_supported(path)?
                no  -> fallback to kreuzberg + OCR
                yes -> ClaudeDocumentExtractor::new()
                         -> is_authenticated()?
                              no  -> fallback to kreuzberg + OCR
                              yes -> extractor.extract(path) -> store_extracted_content()
  no  -> kreuzberg text_check_only()
           -> >= 5000 chars? -> fast path (store extracted pages)
           -> <  5000 chars? -> incremental OCR (per-page, resumable)
```

### oauth-client/ (6 files)

Claude-specific OAuth API client -- the layer that actually sends requests to the Anthropic Messages API.

| File | Purpose |
|------|---------|
| `client.rs` | `ClaudeClient<S: TokenStorage>` -- builder pattern, `.messages()` builder with `.pdf_message()` and `.image_message()` methods, automatic token refresh, streaming support. |
| `auth.rs` | `OAuthFlow`, `OAuthFlowState`, `OAuthConfig` -- PKCE flow state machine, code exchange. Constants: `DEFAULT_AUTHORIZE_URL`, `DEFAULT_TOKEN_URL`, `DEFAULT_REDIRECT_URI`, `DEFAULT_SCOPES`. |
| `models.rs` | `Message`, `ContentBlock`, `MessagesResponse`, `Role`, `StreamEvent`, `Tool`, `ToolChoice`, `TokenInfo` -- the Anthropic API types. `Message::with_pdf()` and `Message::with_image()` construct the vision messages. |
| `transform.rs` | `create_headers()`, `transform_request()` -- builds HTTP headers and request bodies for the Anthropic API. |
| `error.rs` | Claude-specific error types. |
| `mod.rs` | Module root with re-exports. |

**Key methods used by Claude extraction:**

```rust
// Whole-document extraction (PDF as base64 document)
client.messages()
    .model("claude-sonnet-4-20250514")
    .max_tokens(8192)
    .temperature(0.0)
    .system(EXTRACTION_SYSTEM_PROMPT)
    .pdf_message(&pdf_base64, "Extract all text...")  // ContentBlock::Document
    .send()

// Per-page extraction (PNG image of each page)
client.messages()
    .model("claude-sonnet-4-20250514")
    .max_tokens(8192)
    .temperature(0.0)
    .system(EXTRACTION_SYSTEM_PROMPT)
    .image_message(&png_base64, "image/png", "Extract page N of M...")  // ContentBlock::Image
    .send()
```

### oauth-infra/ (17 files)

Shared OAuth 2.0 framework -- token storage, PKCE flow, and the Claude provider registration. This is identical to the `oauth-infra/` in `oauth-claude/` and `oauth-gemini/`.

| Layer | Files | Purpose |
|-------|------:|---------|
| `storage/` | 5 | `TokenStorage` trait + FileTokenStorage (JSON file), MemoryTokenStorage, KeyringTokenStorage, CallbackStorage |
| `auth/` | 5 | `OAuthConfig` builder with `::claude()` preset, `Pkce` generation, `OAuthFlow` state machine, `OAuthFlowState` |
| `providers/` | 2 | `OAuthProvider` trait + `ClaudeProvider` impl (auth URL builder, JSON token exchange) |
| Top-level | 5 | `mod.rs`, `token.rs` (TokenInfo with expiry tracking), `error.rs`, `client.rs`, `callback_server.rs` |

**Why this is needed:**
`ClaudeDocumentExtractor::new()` creates a `FileTokenStorage::app_data_path()` which loads tokens from `~/.local/share/ttrpg-assistant/oauth-tokens.json`. The `ClaudeClient` uses these tokens to authenticate API requests. If the user has previously authenticated via the OAuth PKCE flow (in Settings), the tokens are already stored and Claude extraction works transparently.

## How Claude Extraction Differs From Kreuzberg/OCR

| Aspect | Kreuzberg + OCR | Claude Vision |
|--------|----------------|---------------|
| **Cost** | Free (local) | API usage (claude-sonnet-4) |
| **Speed** | Fast (pdfium), slow (OCR waves) | Network-dependent, ~5-15s per page |
| **Quality** | Good for native text PDFs, mediocre for scans | Excellent for scans, handwriting, complex layouts |
| **Auth required** | No | Yes (Claude OAuth PKCE tokens) |
| **Fallback** | N/A (is the fallback) | Falls back to kreuzberg if unauthenticated |
| **Resumability** | Yes (incremental per-page OCR) | No (whole-document or batch) |
| **External tools** | Tesseract (optional) | pdfinfo + pdftoppm (for parallel extraction) |
| **Page boundaries** | From pdfium page structure | Single page for whole-doc; per-image for parallel |
| **Multi-column** | No special handling | System prompt: "column by column" |
| **Handwriting** | Poor | Explicit support in system prompt |
| **Max file size** | No limit | 10MB for single-call, unlimited via page splitting |

## Import Graph

```
search_pipeline.rs (ORCHESTRATOR — extract_to_raw_with_claude())
  |
  |-- claude_extractor.rs
  |     |-- kreuzberg_extractor.rs (ExtractedContent, Page types)
  |     |     |-- extraction_settings.rs (ExtractionSettings, OcrBackend) [leaf]
  |     |     \-- markdown_parser.rs [leaf]
  |     \-- oauth/claude/client.rs (ClaudeClient<S>)
  |           |-- oauth/claude/auth.rs -> oauth/auth/{flow,config,pkce,state}
  |           |-- oauth/claude/models.rs (Message::with_pdf, Message::with_image)
  |           |-- oauth/claude/transform.rs (headers, request transform)
  |           |-- oauth/providers/claude.rs (PROVIDER_ID)
  |           \-- oauth/storage/* (TokenStorage + backends)
  |
  |-- extraction_settings.rs (TextExtractionProvider::Claude selector)
  |-- pipeline_models.rs (RawDocument, ExtractionResult, TTRPGMetadata)
  |-- slugs.rs, hash.rs [leaf]
  \-- search/{models,config,error}.rs [leaf]
```

## File Count Summary

| Subdir | Files | Layer |
|--------|------:|-------|
| `extractor/` | 4 | Claude extractor + shared output types |
| `pipeline/` | 7 | Orchestrator + pipeline DTOs |
| `oauth-client/` | 6 | Claude-specific API client |
| `oauth-infra/` | 17 | Shared OAuth framework |
| **Total** | **34** | |
