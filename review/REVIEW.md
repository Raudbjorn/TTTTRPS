# BONES Component Review -- Extraction Methodology

This document describes how the two component extractions in `Embedder/` and `StructuredExtractor/` were performed, what each contains, and what their README files cover.

---

## Extraction Method

Both directories were populated by tracing the **local import graph** starting from the entry-point files identified in the BONES architecture mapping. The process:

1. **Identify entry files** from the BONES-to-TTTTRPS mapping table.
2. **Read each file's `use` declarations**, filtering for `crate::` and `super::` imports (local dependencies only). External crate imports (`serde`, `tokio`, `regex`, `reqwest`, etc.) were ignored.
3. **Recurse** into each discovered local dependency, repeating step 2 until the import frontier closes (all referenced local modules are included).
4. **Copy** every file in the closure into `review/<Component>/`, preserving the original `src/` directory structure so relative module paths remain readable.

No files were modified -- these are verbatim copies of the source at the time of extraction.

---

## Embedder/ (4 source files)

### Entry Point

`src/core/search/embeddings.rs` -- the `EmbeddingProvider` trait definition, `EmbeddingConfig`, `EmbeddingCache`, and `CachedEmbeddingProvider` wrapper.

### Import Closure

```
embeddings.rs                        (no local imports -- leaf node)
  ^
  |-- providers/mod.rs               imports EmbeddingConfig, EmbeddingProvider, EmbeddingError, Result from embeddings
  |-- providers/ollama.rs            imports EmbeddingError, EmbeddingProvider, Result from embeddings
  |-- providers/openai.rs            imports EmbeddingError, EmbeddingProvider, Result from embeddings
```

This is a clean, self-contained component. The four files form a complete, compilable unit with no dependencies on anything else in the crate besides external libraries (`async_trait`, `serde`, `reqwest`, `thiserror`, `tokio`).

### README Coverage

The Embedder README explains:

- **What**: Text-to-vector conversion with provider abstraction and caching
- **Key types**: Trait, config, cache, factory, two provider implementations
- **Operation flow**: Startup config -> provider instantiation -> ingestion (batch embed) + query-time (single embed)
- **Integration**: How it connects to hybrid search, ingestion pipeline, query preprocessing, SurrealDB storage, and how it relates to the separate `LLMProvider::embeddings()` method
- **BONES mapping**: Corresponds to the Embedder port; notes missing Voyage/Cohere adapters

---

## StructuredExtractor/ (44 source files)

### Entry Points

Two independent entry points that together cover the StructuredExtractor concept:

1. **`src/ingestion/claude_extractor.rs`** -- LLM-powered document text extraction via Claude vision API
2. **`src/ingestion/ttrpg/mod.rs`** -- Rule-based TTRPG content classification and structured parsing

### Import Closure

```
claude_extractor.rs
  |-- kreuzberg_extractor.rs         (ExtractedContent, Page types)
  |     |-- extraction_settings.rs   (ExtractionSettings, OcrBackend)
  |     |-- markdown_parser.rs       (MarkdownPageParser)
  |-- oauth/claude/*                 (ClaudeClient, FileTokenStorage, TokenStorage)
        |-- oauth/storage/*          (TokenStorage trait + 4 backends)
        |-- oauth/providers/claude.rs + mod.rs  (provider registration, OAuth config)
        |-- oauth/auth/*             (OAuthFlow, PKCE, state management)
        |-- oauth/token.rs           (TokenInfo)
        |-- oauth/error.rs           (AuthError, Error, Result)
        |-- oauth/client.rs          (high-level OAuth client)
        |-- oauth/callback_server.rs (local callback for OAuth redirect)
        |-- oauth/mod.rs             (module root)

ttrpg/mod.rs
  |-- ttrpg/classifier.rs
  |     |-- ttrpg/stat_block.rs      (no further local imports)
  |     |-- ttrpg/random_table.rs    (no further local imports)
  |-- ttrpg/content_mode.rs          (no further local imports)
  |-- ttrpg/attribute_extractor.rs
  |     |-- ttrpg/vocabulary/systems.rs  (GameVocabulary, DnD5eVocabulary)
  |-- ttrpg/game_detector.rs         (no further local imports)
  |-- ttrpg/boundary_scorer.rs       (no further local imports)
  |-- ttrpg/cross_reference.rs       (no further local imports)
  |-- ttrpg/dice_extractor.rs        (no further local imports)
  |-- ttrpg/vocabulary/*             (6 submodules, only internal cross-refs)
```

The OAuth subtree (23 files) is large relative to the core extraction logic because `claude_extractor.rs` depends on the full OAuth 2.0 PKCE authentication flow. This is the transport/auth layer -- without it, Claude API calls can't be made.

The TTRPG tree (17 files) is mostly self-contained. The vocabulary submodules cross-reference each other but have no dependencies outside `ingestion/ttrpg/`.

### README Coverage

The StructuredExtractor README explains:

- **Two halves**: Claude vision extraction (LLM-powered) vs TTRPG content processors (rule-based)
- **Key types**: Full table of all classifiers, parsers, extractors with their files and purposes
- **Vocabulary system**: Six submodules for game-specific term detection, query expansion, and pattern matching
- **OAuth dependency**: Why 23 auth files are included (transport layer for Claude API)
- **Operation flow**: Document extraction path (PDF -> Claude -> ExtractedContent) and classification path (text -> TTRPGClassifier -> parsers -> structured metadata)
- **Integration**: How it connects to the ingestion pipeline, semantic chunker, search indexing, hybrid search weights, NPC generation, and query preprocessing
- **BONES mapping**: Corresponds to the StructuredExtractor port; notes the key architectural difference (rule-based parsers vs BONES's Instructor-pattern LLM extraction)

---

## llm-providers/ (110 source files)

### Entry Points

Four BONES components combined into one extraction:

1. **`src/core/llm/router/provider.rs`** -- `LLMProvider` trait (the LLMClient protocol)
2. **`src/core/llm/router/mod.rs`** -- `LLMRouter` (the ProviderRegistry)
3. **`src/core/llm/providers/`** -- 13 concrete provider implementations
4. **`src/oauth/`** + `src/config.rs` -- OAuth/credential infrastructure (the TokenStore)

### Import Closure

```
router/provider.rs
  |-- router/error.rs, types.rs         (ChatRequest, ChatResponse, LLMError)
  |-- cost.rs                           (ProviderPricing)

router/mod.rs
  |-- cost.rs                           (CostTracker, TokenUsage)
  |-- health.rs                         (HealthTracker, CircuitState)
  |-- router/config.rs, stats.rs, builder.rs, types.rs

providers/mod.rs                        (ProviderConfig enum, PROVIDERS table)
  |-- providers/claude.rs               -> oauth/claude/* (PKCE flow)
  |-- providers/gemini.rs               -> oauth/gemini/* (PKCE flow)
  |-- providers/copilot.rs              -> oauth/copilot/* (Device Code flow)
  |-- providers/openai.rs               (base for 5 OpenAI-compatible wrappers)
  |-- providers/{ollama,google,cohere,openrouter,mistral,groq,together,deepseek,search}.rs

oauth/*                                 (73 files: claude, gemini, copilot, storage, auth, providers)

llm/mod.rs (LLMManager)
  |-- proxy.rs                          (OpenAI-compatible HTTP proxy)
  |-- search_chat/*                     (Meilisearch chat integration, 5 files)

config.rs                               (AppConfig, LlmConfig, persistence)
  |-- voice/types.rs                    (VoiceConfig, transitive)
  |-- search/embeddings.rs              (EmbeddingConfig, transitive)
```

The OAuth tree (73 files) is the largest portion because three providers (Claude, Gemini, Copilot) each have their own complete OAuth module with auth flows, API clients, model types, and response transforms.

### README Coverage

The llm-providers README explains:

- **LLMProvider trait**: All methods and their purposes
- **LLMRouter**: Routing strategies, health/cost tracking, fallback behavior
- **13 providers**: Table with auth methods and notes
- **ProviderConfig**: Factory pattern, credential injection, persistence
- **LLMManager**: Proxy management, Meilisearch integration
- **OAuth infrastructure**: Three auth flows, four storage backends
- **Operation flows**: Startup registration, request routing algorithm, OAuth flow, streaming
- **Integration points**: TUI, Meilisearch chat, NPC generation, document extraction, config persistence
- **BONES mapping**: Direct comparison table + features beyond BONES

---

## ingestion-embedding-pipeline/ (70 source files)

### Entry Points

Five BONES components covering the full document-to-RAG pipeline:

1. **`src/core/storage/ingestion.rs`** -- Chunk ingestion with embedding association
2. **`src/core/search/embeddings.rs`** -- EmbeddingProvider trait (shared with Embedder/)
3. **`src/core/storage/rag.rs`** -- RAG context retrieval and formatting
4. **`src/ingestion/ttrpg/`** -- Content classification (shared with StructuredExtractor/)
5. **`src/tui/services.rs`** -- DI container wiring everything together

### Import Closure

```
storage/ingestion.rs, rag.rs, search.rs, surrealdb.rs, models.rs, schema.rs, migration.rs
  |-- storage/error.rs                  (leaf node)
  |-- search.rs -> preprocess/*         (9 files: typo correction, synonyms, pipeline)
  |-- rag.rs -> search.rs               (hybrid_search, HybridSearchConfig)

search/embeddings.rs                    (leaf node)
  |-- search/providers/{mod,ollama,openai}.rs

ingestion/ttrpg/*                       (17 files, self-contained)

tui/services.rs                         (DI container -- imports entire app)
  |-- config.rs, tui/events.rs, tui/audio.rs
  |-- 18 standalone service files (budget, credentials, session_manager, etc.)
  |-- Deeper trees NOT followed (session/, wilysearch, voice/providers, etc.)
```

The recursion is bounded at services.rs's first-level dependencies. Peer services (personality, voice, campaign, etc.) are included as single files for DI context but their subtrees are not followed -- those are either already in other review directories or are separate concerns.

### README Coverage

The ingestion-embedding-pipeline README explains:

- **Full 9-step pipeline flow**: Document -> Extract -> Classify -> Chunk -> Embed -> Ingest -> Preprocess Query -> Hybrid Search -> RAG -> LLM
- **Content-type-driven search weights**: How rules/lore/notes get different semantic/keyword ratios
- **Key types**: Tables for ingestion, storage, RAG, preprocessing, classification, and DI layers
- **Operation flows**: Startup wiring, ingestion path, query path
- **Integration points**: LLM router, TUI views, personality system, NPC generation
- **BONES mapping**: Direct comparison + features beyond BONES (preprocessing, boundary scoring, TTRPG-aware classification)
- **Recursion boundary**: Explicit list of unresolved deeper imports

---

## feature-set-1/ (85 source files, 8 subdirectories)

### Purpose

Reverse mapping: given 11 BONES architecture gaps/stubs, find the TTTTRPS implementations that fill them. Organized by architectural boundary rather than BONES component name.

### BONES Gaps → TTTTRPS Subdirs

| BONES Gap | Subdir | Files |
|-----------|--------|------:|
| `_FakeVectorStore` + `LanceDBVectorStore` + `PgVectorStore` | `vector-store/` | 9 |
| `_FakeEmbedder` | `embedder/` | 4 |
| `_naive_chunk()` | `chunking/` | 4 |
| `InstructorExtractor` | `structured-extraction/` | 17 |
| `Reranker` / `CohereReranker` | `hybrid-search/` | 8 |
| File upload / ingestion endpoint | `document-extraction/` | 11 |
| Streaming responses | `streaming/` | 7 |
| `VertexLLMClient` | `gemini-oauth/` | 25 |
| `ToolUseOrchestrator` | *(no subdir — no standalone equivalent)* | — |

### Extraction Method

Same import-tracing approach as previous extractions, but starting from the BONES gap description rather than a specific entry-point file. For each gap:

1. Identify which TTTTRPS modules solve the problem described by the gap.
2. Trace local imports (`crate::` / `super::`) to include dependencies.
3. Group into architectural subdirectories — files that cross boundaries are placed in the subdir most aligned with their primary role.
4. Copy verbatim, preserving `src/` directory structure.

### README Coverage

Each subdirectory README explains:
- Which BONES gap(s) it addresses (with status and description)
- What TTTTRPS has instead (implementation summary)
- Key files table
- How it differs from the BONES approach (design tradeoffs)

The top-level `feature-set-1/README.md` has the full 11-row mapping table, file counts, and a note on the ToolUseOrchestrator gap (where TTTTRPS has tool-use types distributed across providers but no unified orchestrator).

### Overlap With Previous Extractions

Some files intentionally duplicate content from `Embedder/`, `StructuredExtractor/`, `llm-providers/`, and `ingestion-embedding-pipeline/`. Each feature-set-1 subdir is self-contained to answer its specific gap question.

---

## file-upload-ingestion/ (103 source files, 5 subdirectories)

### Purpose

Full import closure for the file-upload-to-searchable-content pipeline. Traces the complete path from a user adding a document (PDF/EPUB/DOCX/image/layout JSON) through extraction, classification, chunking, and indexing into the embedded search engine.

### Entry Point

`src/core/search_pipeline.rs` — the `MeilisearchPipeline` orchestrator (1263 lines). This is the top-level coordinator that dispatches to extraction backends, creates chunks with TTRPG classification, and stores everything in the embedded search engine.

### Import Closure

```
search_pipeline.rs (ORCHESTRATOR)
  |-- pipeline_models.rs → ttrpg/{classifier,content_mode,cross_reference,dice_extractor}
  |                          → ttrpg/{stat_block,random_table,attribute_extractor,game_detector}
  |                            → ttrpg/vocabulary/* (6 modules)
  |-- kreuzberg_extractor.rs → {extraction_settings, markdown_parser}
  |-- claude_extractor.rs → kreuzberg_extractor, oauth/claude/* → oauth/{storage,auth,providers,token,...}
  |-- layout_json.rs → kreuzberg_extractor (Page type)
  |-- slugs.rs, hash.rs (leaf nodes)
  |-- search/{models,config,error}.rs (leaf nodes)
  \-- wilysearch/engine::Engine → wilysearch/* (self-contained 46-file tree)
```

### Subdirectory Layout

| Subdir | Files | Content |
|--------|------:|---------|
| `pipeline/` | 8 | MeilisearchPipeline orchestrator, pipeline DTOs, search types |
| `extraction/` | 9 | Kreuzberg + Claude extractors, layout analysis |
| `classification/` | 17 | TTRPG classifiers + vocabulary system |
| `wilysearch/` | 46 | Embedded search engine (engine, core, RAG, preprocessing, vector store) |
| `oauth/` | 23 | OAuth 2.0 PKCE for Claude document extraction |

### README Coverage

The `file-upload-ingestion/README.md` explains:
- Full pipeline flow diagram (extract_to_raw → chunk_from_raw → searchable content)
- Each subdirectory's role and key files
- Complete import graph
- Extraction decision tree (Claude vs kreuzberg vs OCR)
- Resumability and fault tolerance design
- ClassificationContext wiring between pipeline and TTRPG classifiers

### Overlap With Previous Extractions

Several files appear in both this extraction and earlier review directories:
- `classification/` files overlap with `StructuredExtractor/` and `feature-set-1/structured-extraction/`
- `extraction/` files overlap with `feature-set-1/document-extraction/`
- `oauth/` files overlap with `StructuredExtractor/` and `llm-providers/`
- `search/{models,config,error}.rs` are new to this extraction

Files unique to this extraction (not in any previous review directory):
- `core/search_pipeline.rs` — the pipeline orchestrator
- `core/wilysearch/` — the entire 46-file embedded search engine
- `core/search/config.rs` — index constants

---

## oauth-claude/ (33 source files, 4 subdirectories)

### Purpose

Full import closure for the Claude OAuth provider: authenticating against Anthropic via OAuth 2.0 PKCE and enabling the "claude" LLM provider (distinct from the "anthropic" API-key provider). Traces from the TUI settings modal through the OAuth flow, token exchange, token storage, and provider registration in the LLM router.

### Entry Points

Two entry points that together define the feature:
1. `src/core/llm/providers/claude.rs` — the `ClaudeProvider` adapter (1203 lines)
2. `src/tui/views/settings.rs` — the OAuth flow UI and provider setup (2516 lines)

### Subdirectory Layout

| Subdir | Files | Content |
|--------|------:|---------|
| `provider/` | 7 | ClaudeProvider adapter, ProviderConfig::Claude factory, router trait + types, cost tracking |
| `oauth-flow/` | 6 | Claude-specific OAuth client, API models, auth flow, request transforms |
| `oauth-infra/` | 17 | Shared OAuth framework: PKCE, token storage (file/keyring/memory), OAuthProvider trait |
| `tui-integration/` | 3 | Settings view OAuth modal, event types, service wiring |

### README Coverage

The `oauth-claude/README.md` explains:
- End-to-end flow diagram (6 steps: config save → PKCE start → browser auth → code paste → token exchange → provider registration)
- Each subdirectory's role and key files
- Complete import graph
- Claude-specific OAuth quirks (JSON token requests, `?code=true`, no client_secret, hosted redirect)
- Type-erased storage backend design
- TUI modal phase state machine
- Comparison table: Claude OAuth vs API-key providers

### Overlap With Previous Extractions

- `oauth-flow/` and `oauth-infra/` files overlap with `StructuredExtractor/`, `llm-providers/`, and `file-upload-ingestion/oauth/`
- `provider/` router types overlap with `llm-providers/` and `feature-set-1/streaming/`

Files unique to this extraction:
- `tui/views/settings.rs` — complete settings view with OAuth modal (first appearance in any review)
- `tui/events.rs` — TUI event types including `OAuthFlowResult`/`OAuthFlowComplete`
- `tui/services.rs` — service layer with `save_oauth_provider()`

---

## oauth-gemini/ (51 source files, 4 subdirectories)

### Purpose

Full import closure for the Gemini OAuth provider: authenticating against Google via OAuth 2.0 PKCE and enabling the "gemini" LLM provider (distinct from the "google" API-key provider). Traces from the TUI settings modal through the OAuth flow, project discovery, token exchange, and provider registration.

### Entry Points

1. `src/core/llm/providers/gemini.rs` — the `GeminiProvider` adapter (1323 lines)
2. `src/tui/views/settings.rs` — the OAuth flow UI (shared with Claude)

### Subdirectory Layout

| Subdir | Files | Content |
|--------|------:|---------|
| `provider/` | 7 | GeminiProvider adapter, ProviderConfig::Gemini factory, router trait + types, cost tracking |
| `oauth-flow/` | 24 | Gemini-specific OAuth client, auth flow + project discovery, request/response conversion (6 files), API model types (7 files), HTTP + SSE transport (3 files), constants, error |
| `oauth-infra/` | 17 | Shared OAuth framework (identical to oauth-claude/oauth-infra/) |
| `tui-integration/` | 3 | Settings view OAuth modal, event types, service wiring (identical to oauth-claude/) |

### Key Differences From oauth-claude/

The Gemini extraction is 51 files vs Claude's 33, primarily because `oauth-flow/` is 24 files vs 6:
- **Full type conversion layer** (`convert/` — 6 files): Bidirectional translation between TTTTRPS types and Google's native API format
- **Complete API model types** (`models/` — 7 files): Google-native types (GoogleRequest, Content, Part) alongside the TTTTRPS-facing types
- **Custom transport layer** (`transport/` — 3 files): Authenticated HTTP client with token injection + SSE parser with thinking block support
- **Project discovery** (`auth/project.rs`): Post-auth step that finds the GCP project with Cloud Code API enabled and determines subscription tier
- **Local callback server**: Gemini uses `oauth/callback_server.rs` (port 51121) for the OAuth redirect, while Claude uses Anthropic's hosted redirect

### README Coverage

The `oauth-gemini/README.md` explains:
- End-to-end flow diagram (5 steps: config → PKCE + local callback server → browser auth → code exchange + project discovery → provider registration)
- Gemini vs Claude OAuth comparison table (14 dimensions)
- Each subdirectory's role and key files
- Complete import graph
- Gemini-specific complexity: composite tokens, CloudCodeWrapper envelope, thinking model support, dual model families

### Overlap With Previous Extractions

- `oauth-flow/` files overlap with `llm-providers/` and `feature-set-1/gemini-oauth/`
- `oauth-infra/` is identical to `oauth-claude/oauth-infra/`
- `tui-integration/` is identical to `oauth-claude/tui-integration/`
- `provider/` router types overlap with `llm-providers/` and `feature-set-1/streaming/`

---

## oauth-copilot/ (41 source files, 4 subdirectories)

### Purpose

Full import closure for the Copilot provider: authenticating against GitHub via OAuth 2.0 Device Code flow (RFC 8628) and enabling the "copilot" LLM provider. This provider is unique among all providers in the codebase — it serves as **both an LLM provider** (chat completions, streaming) **and an embedding provider** (text-embedding-3-small/large) through a single authentication and provider instance.

### Entry Points

1. `src/core/llm/providers/copilot.rs` — the `CopilotLLMProvider` adapter (1216 lines)
2. `src/tui/views/settings.rs` — the Device Code flow UI (dedicated `DeviceCodeFlow` modal, distinct from the `OAuthPkceFlow` modal used by Claude/Gemini)

### Subdirectory Layout

| Subdir | Files | Content |
|--------|------:|---------|
| `provider/` | 7 | CopilotLLMProvider adapter (with `supports_embeddings() -> true`), ProviderConfig::Copilot factory, router trait + types, cost tracking |
| `oauth-flow/` | 24 | Self-contained Copilot module: Device Code flow, two-step auth (GitHub → Copilot token exchange), chat/embedding API builders, streaming SSE parser, OpenAI + Anthropic bidirectional format conversion |
| `oauth-infra/` | 6 | Shared token storage only (File/Keyring/Memory backends + shared TokenInfo). Does **not** include the shared PKCE framework — Copilot uses Device Code, not PKCE |
| `tui-integration/` | 4 | Settings view with DeviceCodeFlow modal, DeviceFlowUpdateKind events, service wiring, classify_copilot_error() |

### Key Differences From oauth-claude/ and oauth-gemini/

- **Auth flow**: Device Code (RFC 8628) vs PKCE — user enters a code at github.com/login/device instead of being redirected
- **Two-step token**: GitHub OAuth token (long-lived gho_xxx) → exchanged for short-lived Copilot API token (~30 min)
- **No shared PKCE infra**: Copilot has its own auth module; `oauth-infra/` is only 6 files (storage + token type) vs 17 for Claude/Gemini
- **Dual capability**: Only provider that implements both `chat()`/`stream_chat()` AND `embeddings()` through the LLMProvider trait
- **VS Code impersonation**: Client sends headers mimicking the official VS Code Copilot extension
- **Dedicated TUI modal**: `DeviceCodeFlow` with polling phases, vs the shared `OAuthPkceFlow` modal
- **Error classification**: `classify_copilot_error()` maps technical device flow errors to user-friendly messages
- **Bidirectional format conversion**: OpenAI ↔ Copilot and Anthropic ↔ Copilot transforms (neither Claude nor Gemini has this)

### README Coverage

The `oauth-copilot/README.md` explains:
- End-to-end flow diagram (6 steps: config → device code request → user authorization → background poll loop → token exchange → provider registration)
- Two-step authentication lifecycle (GitHub token → Copilot token with 60-second proactive refresh)
- Dual LLM + embedding capability design
- Each subdirectory's role and key files
- Complete import graph
- VS Code impersonation headers
- 3-provider comparison table (16 dimensions: Claude vs Gemini vs Copilot)
- Token mapping between Copilot's TokenInfo and the shared gate TokenInfo
- Device Code modal phase state machine

### Overlap With Previous Extractions

- `provider/` router types overlap with `llm-providers/`, `oauth-claude/provider/`, and `oauth-gemini/provider/`
- `oauth-infra/` storage files overlap with `oauth-claude/oauth-infra/storage/` and `oauth-gemini/oauth-infra/storage/` (subset — 6 vs 17 files)
- `tui-integration/` settings.rs and events.rs overlap with `oauth-claude/tui-integration/` and `oauth-gemini/tui-integration/`

Files unique to this extraction:
- `oauth/copilot/` — entire 24-file self-contained Copilot OAuth module (first appearance in any review)
- `services/oauth.rs` — `classify_copilot_error()` helper (first appearance)
- `providers/copilot.rs` — `CopilotLLMProvider` with dual LLM+embedding support (first appearance)

---

## claude-extract/ (34 source files, 4 subdirectories)

### Purpose

Full import closure for the Claude vision-based document extraction path: sending scanned/image-only PDFs to the Anthropic Messages API for high-quality text extraction. This is the quality fallback when kreuzberg + Tesseract OCR produces poor results (complex layouts, handwriting, low-text scanned documents).

### Entry Points

1. `src/ingestion/claude_extractor.rs` — `ClaudeDocumentExtractor<S: TokenStorage>` (716 lines)
2. `src/core/search_pipeline.rs` — `extract_to_raw_with_claude()` method (the orchestrator that dispatches to Claude)

### Subdirectory Layout

| Subdir | Files | Content |
|--------|------:|---------|
| `extractor/` | 4 | `ClaudeDocumentExtractor` with two strategies (whole-document PDF or parallel per-page PNG via pdftoppm), shared `ExtractedContent`/`Page` types, extraction settings |
| `pipeline/` | 7 | `MeilisearchPipeline` orchestrator with Claude dispatch, pipeline DTOs, slug generation, search types |
| `oauth-client/` | 6 | Claude-specific OAuth API client (`ClaudeClient` with `.pdf_message()` and `.image_message()` builders) |
| `oauth-infra/` | 17 | Shared OAuth framework (storage backends, PKCE flow, Claude provider registration) |

### Key Design

- **Two extraction strategies**: whole-document (base64 PDF via `.pdf_message()`) for files <= 10MB, parallel page-by-page (pdftoppm -> PNG -> `.image_message()`) for larger files
- **Silent fallback**: If Claude OAuth is not authenticated, falls back to kreuzberg + OCR without error — the user never sees a failure
- **Deterministic extraction**: Temperature 0.0, system prompt enforces no summarization or commentary
- **External tool deps**: `pdfinfo` (page count) and `pdftoppm` (page rendering) for the parallel path

### README Coverage

The `claude-extract/README.md` explains:
- End-to-end flow diagram (5 steps: provider selection -> auth check -> extraction -> API response -> raw page storage)
- Both extraction strategies with API call details
- Pipeline decision tree for provider selection
- System prompt text and extraction guidelines
- Comparison table: Claude vision vs kreuzberg/OCR (12 dimensions)
- Complete import graph

### Overlap With Previous Extractions

- `oauth-client/` and `oauth-infra/` are identical to `oauth-claude/oauth-flow/` and `oauth-claude/oauth-infra/`
- `pipeline/search_pipeline.rs` appeared in `file-upload-ingestion/pipeline/`
- `extractor/kreuzberg_extractor.rs` appeared in `file-upload-ingestion/extraction/`
- `extractor/extraction_settings.rs` appeared in `file-upload-ingestion/extraction/`

Files unique to this extraction:
- `claude_extractor.rs` appeared in `file-upload-ingestion/extraction/` but here it is the primary entry point with full dependency closure traced from its perspective

---

## feature-set-2/ (19 source files, 3 subdirectories)

### Purpose

Three interconnected TTRPG text processing systems: document cross-reference detection during ingestion, game-specific vocabulary for content enrichment and query expansion, and NPC speech pattern generation with dialect transformation.

### Entry Points

1. `src/ingestion/ttrpg/cross_reference.rs` — `CrossReferenceExtractor` (838 lines, self-contained)
2. `src/ingestion/ttrpg/vocabulary/mod.rs` — TTRPG vocabulary knowledge base (7 files, 2,902 lines)
3. `src/core/npc_gen/dialects.rs` — `DialectTransformer` (1,002 lines)
4. `src/core/npc_gen/vocabulary.rs` — `VocabularyBank` (840 lines)

### Subdirectory Layout

| Subdir | Files | Lines | Content |
|--------|------:|------:|---------|
| `cross-reference/` | 1 | 838 | Regex-based detection of 5 reference types (Page, Chapter, Section, Table, Figure) with confidence scores and character offsets |
| `vocabulary/` | 7 | 2,902 | Static vocabulary for 11+ game systems, genre/category/publisher detection, query expansion, dice/stat-block pattern recognition |
| `npc-dialect/` | 11 | 7,908 | `DialectTransformer` (phonetic + grammatical rules with intensity-gated probability), `VocabularyBank` (categorized phrases with weighted selection), `CulturalNamingRules` (7 name structures), NPC generator, archetype vocabulary bridge |

### Key Design

- **Cross-reference extractor**: Stateless, no local deps -- compiled regex patterns with confidence scoring, used during ingestion to detect inter-document links
- **Vocabulary system**: 10,000+ terms across 11 game systems, all static `&[&str]` data -- zero runtime cost. Query expansion resolves abbreviations (`ac` -> `armor class`, `hp` -> `hit points`)
- **Dialect transformer**: Probabilistic rule application -- each rule's `frequency` is multiplied by intensity probability (Light 20% / Moderate 50% / Heavy 80%). Global thread-safe regex cache (`RwLock<HashMap>`) for compiled patterns
- **NPC vocabulary banks**: Three formality tiers (formal/casual/hostile) with frequency-weighted selection and placeholder substitution (`{deity}`, `{title}`)
- **Cultural naming**: 7 name structures including Patronymic, Matronymic, PrefixRootSuffix (synthetic names), and GivenEpithet

### README Coverage

The `feature-set-2/README.md` explains:
- End-to-end flow for both ingestion path and NPC speech generation path
- Dialect transformation pipeline with worked example
- Intensity levels and probability math
- VocabularyBank phrase selection schema
- Three-system comparison table (7 dimensions)
- Complete import graph for all 3 subdirectories

### Overlap With Previous Extractions

- No overlap -- these files have not appeared in any previous extraction
- `archetype/mod.rs` is a subset of the full archetype module (only re-exports relevant to vocabulary)
- `npc_gen/generator.rs` imports from `core::character_gen` and `core::llm` which are outside this closure

Files unique to this extraction:
- All 19 files are first appearances in the review directory

---

## feature-set-3/ (28 source files, 3 subdirectories)

### Purpose

Four runtime and ingestion-time systems: search query preprocessing (SymSpell typo correction + bidirectional synonym expansion), TTRPG content classification during document ingestion (20 game systems, 6 content modes, stat blocks, dice expressions, boundary scoring), live combat state management (initiative, HP, advanced conditions with 12 duration types), and session timeline/notes/planning.

### Entry Points

1. `src/core/preprocess/pipeline.rs` -- `QueryPipeline` orchestrator (306 lines)
2. `src/ingestion/ttrpg/classifier.rs` -- `TTRPGClassifier` (548 lines)
3. `src/core/session/combat.rs` -- `CombatState` and `Combatant` (524 lines)
4. `src/core/session_manager.rs` -- `SessionManager` orchestrator (1,385 lines)

### Subdirectory Layout

| Subdir | Files | Lines | Content |
|--------|------:|------:|---------|
| `query-preprocessing/` | 9 | 2,509 | `QueryPipeline`: normalize -> SymSpell typo correction (3 dictionary layers) -> synonym expansion (multi-way + one-way + 60 TTRPG defaults) -> ProcessedQuery with separate outputs for vector and BM25 search |
| `ttrpg-classification/` | 9 | 5,520 | `GameSystem` detection (20 variants), `ContentMode` classification (Crunch/Fluff/Mixed/Example/Optional/Fiction with search weights), `StatBlockParser`, `DiceExtractor`, `RandomTableParser`, `BoundaryScorer` (9 boundary types for semantic chunking) |
| `combat-session/` | 10 | 6,200 | `CombatState` + `Combatant` (initiative, HP, AC), `ConditionTracker` (12 duration types including UntilSave), `SessionTimeline` (30+ event types, 5 severity levels), `NotesManager` (13 note categories, AI categorization), `SessionPlan` with pacing beats, `SessionSummary` with recap generation. Database persistence for combat + sessions |

### Key Design

- **Query pipeline dual output**: Typo-corrected text goes to embedding generation (vector search), while synonym-expanded text generates BM25 OR-groups. The two paths serve different search modalities
- **Dictionary layering**: TTRPG corpus terms get 10x frequency boost over English base, ensuring game-specific terms like "tarrasque" never get corrected to English words
- **Content mode weights**: Crunch content gets 1.2x search weight (precision matters for rules), Fiction gets 0.85x (narrative is less frequently searched for exact matches)
- **Combat + Conditions coupling**: Each `Combatant` embeds a `ConditionTracker` with 12 duration types and auto-removal. Conditions can expire by turns, rounds, saves, or triggers
- **Session orchestration**: `SessionManager` uses `RwLock<HashMap>` for thread-safe access to sessions, timelines, and notes. Re-exports combat types for backward compatibility
- **Session plan state machine**: Draft -> Ready -> InProgress -> Completed/Canceled with validated transitions

### README Coverage

The `feature-set-3/README.md` explains:
- End-to-end flow for all four features (search path, ingestion path, session path)
- Dictionary layering table and synonym expansion output format
- Game system enumeration (20 variants) and ContentMode search weights
- Combat state machine diagram
- All 12 condition duration types with examples
- Four-system comparison table (7 dimensions)
- Complete import graph for all 3 subdirectories

### Overlap With Previous Extractions

- `ttrpg-classification/attribute_extractor.rs` depends on `vocabulary/` from feature-set-2 (not re-copied)
- `database/combat.rs` and `database/sessions.rs` depend on `database/models/` (not extracted -- outside closure scope)
- No other file overlap with previous extractions

Files unique to this extraction:
- All 28 files are first appearances in the review directory (except the vocabulary dependency noted above)

---

## feature-set-4/ (96 source files, 7 subdirectories) -- BONES Gap Analysis

### Purpose

Features that BONES either lacks entirely or has only stub/CRUD implementations for. **Source: the TTTRPS meili-dev branch** at `/mnt/mrgr/dev/TTTRPS/meili-dev/TTTRPS/src-tauri/src/`, NOT the current TTTTRPS repo. These files were copied verbatim from the original Tauri+Leptos codebase to document what BONES needs to reach feature parity.

### Entry Points

1. `src-tauri/src/core/archetype/registry.rs` -- `ArchetypeRegistry` (893 lines)
2. `src-tauri/src/core/campaign/generation/orchestrator.rs` -- `GenerationOrchestrator` (819 lines)
3. `src-tauri/src/core/personality/blender.rs` -- `PersonalityBlender` (974 lines)
4. `src-tauri/src/core/location_gen/mod.rs` -- `LocationGenerator` (1,126 lines)
5. `src-tauri/src/core/meilisearch_chat/mod.rs` -- `DMChatManager` (424 lines)
6. `src-tauri/src/core/ttrpg_search/result_ranker.rs` -- `ResultRanker` with RRF (392 lines)
7. `src-tauri/src/core/character_gen/mod.rs` -- `CharacterGenerator` trait (339 lines)

### Subdirectory Layout

| Subdir | Files | Lines | Content |
|--------|------:|------:|---------|
| `archetype-registry/` | 12 | 12,228 | Hierarchical archetype resolution (Role>Race>Class>Setting>ID), LRU cache, setting packs, vocabulary banks, Meilisearch integration |
| `campaign-generation/` | 39 | 25,447 | Multi-phase orchestrator, 10-file generation engine, 5-file grounding layer with citations, conversation threading, wizard flow, dice engine, random tables, quick ref cards, recaps, cheat sheets, world state, relationships, versioning |
| `personality-blending/` | 15 | 11,317 | PersonalityBlender with weighted interpolation (numeric/categorical/list), 8 gameplay contexts, LRU cache (100), context detection from keywords + session state, Meilisearch templates, YAML loading |
| `location-generation/` | 3 | 2,049 | Template + AI generation for taverns/dungeons/cities/wilderness, inhabitants/secrets/encounters/connections |
| `meilisearch-chat/` | 5 | 2,078 | RAG-powered conversational search: HTTP+SSE to Meilisearch chat endpoint, tool calling for structured search, inline citations from indexed rules |
| `ttrpg-search-pipeline/` | 8 | 3,667 | Query parsing (negation/required/quoted), RRF ranking (k=60, 0.6/0.4 semantic/keyword), antonym penalty (brave<->cowardly), async indexing queue |
| `character-generation/` | 14 | 6,246 | 10-system character sheet framework (D&D 5e, PF2e, CoC, Shadowrun, Warhammer, WoD, Cyberpunk, Fate, Dungeon World, GURPS) with LLM-powered backstory |

### Key Design

- **Archetype resolution hierarchy**: Role > Race > Class > Setting > Direct ID, with setting pack overrides for world-specific behavior (e.g., Forgotten Realms dwarves vs generic dwarves)
- **Campaign generation orchestration**: Template registry -> context assembly (world state + relationships + grounding search) -> LLM generation -> trust scoring -> acceptance -> world state update -> citation persistence
- **Personality blending**: Weighted average for numerics, highest-weight selection for categoricals, proportional selection for lists, tone normalized to sum=1.0, formality clamped [1,10]. LRU-cached (100 entries, tokio::sync::Mutex)
- **Meilisearch Chat**: Meilisearch's built-in chat completions API with tool calling -- the DM asks questions and Meilisearch auto-searches indexed rulebooks/lore to ground the response with citations
- **RRF ranking**: `final = 0.6 * (1/(k+semantic_rank)) + 0.4 * (1/(k+keyword_rank)) + attribute_bonus - antonym_penalty + exact_match_boost`
- **Character generation**: `CharacterGenerator` trait with per-system implementations. Each system has its own stat generation method (4d6-drop-lowest for D&D, 3d6x5 for CoC, priority matrix for Shadowrun, point-buy for GURPS)

### README Coverage

The `feature-set-4/README.md` explains:
- Full feature inventory table with BONES gap assessment (11 features)
- Each subdirectory with file listings, line counts, architecture
- Archetype resolution hierarchy with worked example
- Campaign generation orchestration flow (5-step pipeline)
- Personality blending rules by field type (5 strategies)
- Context-aware switching flow diagram
- Location structure schema
- Meilisearch Chat flow with tool calling
- RRF scoring formula with all components
- Query parsing examples with constraint extraction
- Character generation system comparison (10 systems)
- Cross-feature dependency graph
- BONES vs TTTRPS comparison table (11 features x 3 columns)

### Overlap With Previous Extractions

- **This extraction is from a different codebase** (`/mnt/mrgr/dev/TTTRPS/meili-dev/TTTRPS/`) -- no file-level overlap is possible with feature-set-1 through feature-set-3 which are from the current repo
- Some modules exist in both codebases in evolved forms (e.g., NPC dialect/vocabulary, personality base types)
- Setting packs (`setting_pack.rs`, `setting_pack_loader.rs`) and archetype vocabulary (`vocabulary.rs`) were also extracted in feature-set-2's `npc-dialect/archetype/` from the current repo

---

## codebase-analysis/ (3 external codebases analyzed in-place)

### Purpose

Analysis of three related codebases that form the Meilisearch search infrastructure stack. These are examined in-place (not file-copied) because they are entire codebases, not feature closures.

### Codebases Analyzed

| Codebase | Path | Branch | Scale | Role |
|----------|------|--------|-------|------|
| **meili-dev** | `/mnt/mrgr/dev/meili-dev/` | `feat/anthropic-chat-completion` | 659 files, 245,969 lines (Meilisearch) + 519 files, 225,846 lines (TTTRPS) | Custom Meilisearch fork with Anthropic Claude chat completions + embedded meilisearch-lib SDK |
| **TTRPS-meili-migration** | `/mnt/mrgr/dev/TTRPS-meili-migration/` | `feat/unified-meilisearch-migration` | 547 files, 240,621 lines (backend) + 140 files, 53,136 lines (Leptos frontend) + 641 files, 238,121 lines (embedded meili) | TTTRPS app migrating from meilisearch-sdk to meilisearch-lib, adding SurrealDB unified storage |
| **meilisearch-lib-standalone** | `/mnt/mrgr/dev/meilisearch-lib-standalone/` | N/A (not a git repo) | 6 files, 368 lines | Superseded prototype of embedded Meilisearch wrapper |

### Key Findings

- **meili-dev** adds two things to upstream Meilisearch: (1) Anthropic Claude as a chat provider (5,324 lines in `routes/chats/anthropic.rs`), (2) `meilisearch-lib` embedded SDK (37 files, 12,971 lines) for programmatic access without HTTP
- **TTRPS-meili-migration** is the same TTTRPS app (same GitHub remote: `Raudbjorn/TTTRPS`) on a migration branch. It embeds the meili-dev fork and adds SurrealDB unified storage (9 files, 7,190 lines) with a resumable migration pipeline
- **meilisearch-lib-standalone** is a 368-line early prototype that proved the concept of embedding milli directly. Superseded by meili-dev's full `meilisearch-lib` crate (35x larger)
- All three codebases are **historical predecessors** of the current TTTTRPS repo, which has completed the SurrealDB migration and dropped Meilisearch entirely

### README Coverage

The `codebase-analysis/README.md` explains:
- Full relationship map showing evolution: standalone prototype -> meili-dev fork -> migration branch -> current TTTTRPS
- Detailed breakdown of meili-dev's 7 custom commits ahead of upstream
- Anthropic chat completions architecture (provider dispatch, streaming, tool call conversion)
- SurrealDB storage layer schema (BM25 analyzers, HNSW 768-dim vectors, graph tables)
- Migration strategy (3 systems -> 1 system) with code locations
- Side-by-side comparison tables between branches and between the standalone prototype and full SDK
- What BONES could learn from each codebase

---

## feature-set-5/ (340 source files, 14 subdirectories) -- MDMAI BONES Gap Analysis

### Purpose

Features from the MDMAI codebase (`/mnt/mrgr/dev/MDMAI/`) that BONES either lacks or has in significantly smaller form. MDMAI is a Python-first implementation using the Model Context Protocol (MCP) as its core architecture, with a FastAPI WebSocket bridge and Tauri+SvelteKit desktop application. This is the largest extraction at 340 files (182,683 lines), reflecting MDMAI's enterprise-oriented infrastructure compared to BONES' domain-depth approach.

### Entry Points

1. `src/main.py` — FastMCP server entry (969 lines), registers 30+ MCP tools
2. `src/ai_providers/enterprise_router.py` — Enterprise AI routing orchestrator (1,205 lines)
3. `src/security/security_manager.py` — Security coordinator (534 lines)
4. `src/context/context_manager.py` — Context orchestrator (834 lines)
5. `src/model_selection/intelligent_model_selector.py` — Model selection (1,123 lines)
6. `src/bridge/bridge_server.py` — FastAPI WebSocket/SSE bridge (812 lines)
7. `desktop/frontend/src-tauri/src/mcp_bridge.rs` — Tauri MCP subprocess bridge (1,234 lines)

### Subdirectory Layout

| Subdir | Files | Lines | Content |
|--------|------:|------:|---------|
| `ai-provider-infrastructure/` | 11 | 4,786 | Circuit breaker routing, fallback, 3 provider impls, unified streaming (trimmed from 58 files / 34,663 lines — enterprise routing, SLA, load balancing, cost tracking, rate limiting, metrics removed) |
| `enterprise-security/` | 3 | 1,873 | Input validation, rate limiting, audit logging (trimmed from 21 files / 12,160 lines — RBAC, JWT, Redis sessions, credential rotation, sandboxing removed as irrelevant to single-user local app) |
| `context-management/` | 14 | 10,119 | Context persistence (PostgreSQL), versioning + rollback, Redis pub/sub sync, provider-agnostic translation, zstd compression |
| `model-selection/` | 11 | 7,432 | 7 selection modes, task categorization (8 TTRPG types), A/B testing with statistical significance, preference learning, decision trees |
| `performance-system/` | 11 | 5,383 | Multi-tier caching (LRU + LFU), parallel processing, database optimization, performance monitoring |
| `search-system/` | 10 | 5,225 | ChromaDB + BM25 hybrid search, query completion, query clarification, search analytics |
| `mcp-bridge/` | 12 | 3,862 | FastAPI WebSocket/SSE bridge, MCP subprocess lifecycle, session management, protocol translation |
| `ttrpg-features/` | 24 | 14,694 | Campaign (2,554), character generation with 6 genres (8,797), personality (1,806), session (1,537) |
| `document-processing/` | 11 | 4,965 | PDF/ebook extraction, semantic chunking, embedding generation, content enrichment, adaptive learning |
| `source-management/` | 7 | 3,141 | Source lifecycle (add/validate/organize), quality validation, flavor text integration |
| `core-infrastructure/` | 8 | 3,654 | Audit logging, structured logging, general utilities (trimmed from 17 files / 6,838 lines — ChromaDB wrapper, connection pool, Result pattern, error recovery removed as Rust-native) |

### Key Design

- **MCP-first architecture**: All TTRPG functionality exposed as `@mcp.tool()` functions callable by any MCP client (Claude Desktop, custom clients). The FastAPI bridge translates WebSocket/SSE from web browsers into MCP stdio JSON-RPC for the subprocess
- **Enterprise AI routing**: `EnterpriseRouter` composes 7 subsystems (IntelligentRouter, FallbackManager, LoadBalancer, ModelRouter, CostOptimizer, HealthMonitor, SLAMonitor). Circuit breaker pattern per provider with CLOSED→OPEN→HALF_OPEN state machine
- **A/B testing**: Statistically rigorous model comparison with scipy significance testing, 6 experiment types (model, provider, parameter, strategy, cost, latency), hypothesis-driven with automated termination
- **Multi-backend storage**: ChromaDB for vectors, PostgreSQL for context, Redis for real-time sync, JSON for usage logs — vs BONES' single SurrealDB
- **Process management**: Tauri manages MCP Python server as a subprocess with lifecycle events, auto-restart, resource monitoring (CPU/memory), and health checks

### README Coverage

The `feature-set-5/README.md` explains:
- Full MDMAI architecture diagram (MCP server → bridge → desktop)
- Scale breakdown (231K LOC across Python/TypeScript/Rust)
- Each of 14 subdirectories with file tables and key types
- BONES vs MDMAI comparison tables per feature area (12 tables)
- Cross-feature dependency graph
- Gap analysis summary: what MDMAI has that BONES lacks (12 features), and what BONES has that MDMAI lacks (10 features)
- Architectural differences table (10 dimensions)

### Overlap With Previous Extractions

- **This extraction is from a different codebase** (`/mnt/mrgr/dev/MDMAI/`) — no file-level overlap is possible with any previous extraction
- Some concepts exist in both codebases (LLM routing, search, campaign/character/personality/session management) but in fundamentally different implementations (Python vs Rust, MCP vs direct calls, ChromaDB vs SurrealDB)
- MDMAI's character generation supports 6 genres (fantasy, cyberpunk, horror, sci-fi, post-apocalyptic, superhero) vs BONES' fantasy focus; BONES has far deeper TTRPG domain features (dialects, archetypes, content classification)

---

## copilot-embeddr/ (31 source files, 4 subdirectories)

### Purpose

Import closure for GitHub Copilot's dual role as both LLM and embedding provider. Traces the full path from `LLMProvider::embeddings()` through the Copilot OAuth client to the `/embeddings` API endpoint, including Device Code authentication and shared token storage.

### Subdirectory Layout

| Subdir | Files | Lines | Content |
|--------|------:|------:|---------|
| `provider/` | 6 | 3,203 | `LLMProvider` trait, `CopilotLLMProvider` adapter (only provider with `supports_embeddings() -> true`), `ProviderConfig::Copilot` factory, cost tracking |
| `copilot-api/` | 15 | 3,364 | Self-contained Copilot gate module: `CopilotClient` with `.embeddings()` builder, `EmbeddingsRequestBuilder` (fluent, POST `/embeddings`), Device Code auth flow (GitHub token -> Copilot API token with auto-refresh), embedding request/response models |
| `embedding-infra/` | 4 | 844 | Alternative `EmbeddingProvider` trait + Ollama/OpenAI providers — included for context showing the two parallel embedding architectures |
| `oauth-storage/` | 6 | 2,953 | Shared token persistence (File/Keyring/Memory backends, `TokenInfo`, shared with Claude + Gemini OAuth) |

### Key Design

- **Two independent embedding paths**: `EmbeddingProvider` trait (Ollama/OpenAI, purpose-built) and `LLMProvider::embeddings()` (Copilot only — the only provider that overrides the default `Err(EmbeddingNotSupported)`)
- **No bridge** between the two paths — consumers choose one or the other
- **Two-step token**: GitHub Device Code flow produces long-lived `gho_xxx` token, exchanged for ~30-min Copilot API token with proactive refresh
- **Default model**: `text-embedding-3-small` (1536 dimensions)
- **VS Code impersonation**: Client sends headers mimicking the official VS Code Copilot extension

### README Coverage

The `copilot-embeddr/README.md` explains:
- Architecture diagram showing both embedding paths
- Embedding request flow (4-step: provider → client → builder → API)
- Two-step token lifecycle (Device Code → GitHub token → Copilot token)
- All 4 subdirectories with file tables
- `EmbeddingProvider` vs `LLMProvider::embeddings()` comparison table (7 dimensions)
- What's excluded and why (chat builders, transform layer, TUI views)

### Overlap With Previous Extractions

- `provider/` files overlap with `llm-providers/` and `oauth-copilot/provider/`
- `copilot-api/` files overlap with `oauth-copilot/oauth-flow/`
- `oauth-storage/` files overlap with `oauth-copilot/oauth-infra/`, `oauth-claude/oauth-infra/storage/`, and `oauth-gemini/oauth-infra/storage/`
- `embedding-infra/` files overlap with `Embedder/` and `ingestion-embedding-pipeline/`

Files unique to this extraction:
- None — this extraction reframes existing files around the "Copilot as embedding provider" architectural question, combining files that were previously split across 4+ different review directories

---

## voice/ (104 source files, 6 subdirectories) -- Cross-Codebase Voice Evolution

### Purpose

Cross-codebase extraction of voice/TTS generation systems across 15 codebases (7 distinct implementations by content hash), tracing the evolution from a 439-line standalone crate to an 8,642-line multi-provider system with priority queuing, LRU caching, voice profiles, and automated provider installation. Unlike other extractions (which compare BONES to one source codebase), this one synthesizes implementations from `aural/`, `TTTRPS-2/`, `proxies/add-gemini/`, `AI-RPG/remove-claude/`, `meili-dev/TTTRPS/`, `TTRPS-meili-migration/`, and the current TTTTRPS repo.

### BONES Status

Voice is defined as a protocol interface (`_draft.py`: `VoiceProfile`, `regenerate_voice`) with **zero implementation**. This is a complete gap.

### Subdirectory Layout

| Subdir | Files | Lines | Stage | Source |
|--------|------:|------:|-------|--------|
| `aural-crate/` | 7 | 439 | Standalone proof of concept | `aural/crates/aural/src/` |
| `rust-stub/` | 8 | 769 | Early Tauri skeleton (4 providers) | `TTTRPS-2/src-tauri/` |
| `python-mcp/` | 11 | 4,300 | Python MCP with emotion + health + streaming | `TTTRPS-2/original-project/` |
| `rust-pre-queue/` | 25 | 9,449 | 10 providers + cache + profiles + Leptos UI | `proxies/add-gemini/` + `AI-RPG/remove-claude/` (UI only) |
| `rust-full/` | 26 | 8,030 | Full system with priority queue | `meili-dev/TTTRPS/src-tauri/` |
| `rust-tui/` | 27 | 8,642 | TUI port + alternative VecDeque queue | `TTTTRPS/src/core/voice/` |
| **Total** | **104** | **31,629** | | |

### Key Design

- **Provider trait** (all versions): `synthesize()`, `list_voices()`, `check_usage()` — async trait pattern
- **Priority queue** (rust-full, rust-tui): Binary heap with 5 priority levels (Urgent > High > Normal > Batch > Low), job retry, event emission
- **Audio cache** (rust-full, rust-tui, python-mcp): LRU with disk storage, SHA256 keys from (text + provider + voice_id + settings), tag-based retrieval (session/npc/campaign), 500MB default
- **Emotion control** (python-mcp only): 11 emotions mapped to provider-specific parameters (stability, pitch, speed)
- **Voice profile mapper** (python-mcp only): Personality traits → voice parameters (tone → emotion, traits → pitch/speed/roughness)
- **Leptos UI** (rust-pre-queue only): Voice settings panel + profile manager — the only voice UI found across all codebases

### README Coverage

The `voice/README.md` explains:
- ASCII evolution timeline (aural → stub → pre-queue → full → tui, with python-mcp as independent branch)
- Content hash provenance table mapping 12 directories to 7 distinct implementations
- Full file listings for all 6 subdirectories
- Provider trait signature and queue/cache architecture diagrams
- Cross-version feature matrix (16 features × 6 versions)
- BONES gap analysis (14 unimplemented features)
- Recommended implementation path for BONES (5 steps, starting from aural-crate types)

### Overlap With Previous Extractions

- `rust-tui/` files are from the current TTTTRPS repo (`src/core/voice/`) — first appearance in the review directory
- `rust-full/` files are from `meili-dev/TTTRPS/` — same source codebase as feature-set-4
- `python-mcp/` files are from `TTTRPS-2/original-project/` — not previously extracted
- `aural-crate/` and `rust-stub/` are from standalone codebases — not previously extracted
- `rust-pre-queue/leptos-ui/` files are from `AI-RPG/remove-claude/frontend/` — only Leptos voice UI in any extraction

---

## What's NOT Included

- **Module root files** (`src/core/search/mod.rs`, `src/ingestion/mod.rs`): These are re-export hubs that pull in many unrelated modules. Including them would bring the entire search or ingestion subsystem.
- **External crate dependencies**: Only local (`crate::` / `super::`) imports were traced. The crates these files depend on are: `async_trait`, `serde`, `thiserror`, `tokio`, `reqwest`, `regex`, `once_cell`, `base64`, `tempfile`, `kreuzberg`, `log`.
- **Callers**: Files that *use* the Embedder or StructuredExtractor (like `hybrid.rs`, `search_pipeline.rs`, `services.rs`) are not included -- only the component itself and what it depends on.
- **Tests**: Test modules at the bottom of source files are included (they're part of the file), but no separate test harness files.
