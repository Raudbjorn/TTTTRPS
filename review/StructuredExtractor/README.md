# StructuredExtractor

## What It Does

The StructuredExtractor subsystem has two complementary halves:

1. **Claude Document Extractor** (`ingestion/claude_extractor.rs`) -- Uses Claude's vision API to extract text from PDFs and images. Handles scanned documents, complex layouts, and handwritten annotations where traditional OCR fails.

2. **TTRPG Content Processors** (`ingestion/ttrpg/`) -- A suite of rule-based classifiers, parsers, and extractors that identify and structure game-specific content: stat blocks, random tables, spells, dice expressions, cross-references, and more.

Together they form a pipeline: raw documents go in, structured TTRPG-aware content comes out.

## Key Types

### Claude Document Extractor

| Type | File | Purpose |
|------|------|---------|
| `ClaudeDocumentExtractor<S>` | `claude_extractor.rs` | Generic over `TokenStorage`; extracts text via Claude vision API |
| `ClaudeExtractorConfig` | `claude_extractor.rs` | Model, max tokens, temperature, page-splitting threshold |
| `ExtractedContent` | `kreuzberg_extractor.rs` | Shared output type: content, pages, metadata |
| `Page` | `kreuzberg_extractor.rs` | Single page with number + text content |

### TTRPG Classifiers & Parsers

| Type | File | Purpose |
|------|------|---------|
| `TTRPGClassifier` | `ttrpg/classifier.rs` | Classifies text chunks into `TTRPGElementType` (StatBlock, RandomTable, Spell, etc.) |
| `StatBlockParser` | `ttrpg/stat_block.rs` | Parses creature stat blocks into `StatBlockData` (abilities, features, speed) |
| `RandomTableParser` | `ttrpg/random_table.rs` | Parses roll tables into `RandomTableData` with entries and dice notation |
| `AttributeExtractor` | `ttrpg/attribute_extractor.rs` | Extracts damage types, conditions, alignments with confidence scores |
| `ContentModeClassifier` | `ttrpg/content_mode.rs` | Classifies text as Crunch (rules) vs Fluff (narrative) vs Example |
| `GameSystem` / `detect_game_system()` | `ttrpg/game_detector.rs` | Auto-detects D&D 5e, Pathfinder 2e, CoC, etc. from vocabulary patterns |
| `BoundaryScorer` | `ttrpg/boundary_scorer.rs` | Scores text positions for semantic splitting quality |
| `CrossReferenceExtractor` | `ttrpg/cross_reference.rs` | Extracts page/chapter/table/figure references |
| `DiceExtractor` | `ttrpg/dice_extractor.rs` | Parses dice notation (2d6+3), DCs, modifiers |

### Vocabulary System

| Module | Purpose |
|--------|---------|
| `vocabulary/data.rs` | Static term lists: classes, races, system terms, publishers |
| `vocabulary/systems.rs` | `GameVocabulary` trait + D&D 5e / PF2e implementations |
| `vocabulary/detection.rs` | Genre, content category, publisher detection from text |
| `vocabulary/query.rs` | Query expansion, fuzzy matching, spell correction, stop words |
| `vocabulary/patterns.rs` | Source book, header, dice pattern regex detection |
| `vocabulary/config.rs` | Chunking and fusion configuration constants |

### OAuth/Claude Client (transitive dependency)

The `claude_extractor` authenticates via an OAuth 2.0 PKCE flow. The full `oauth/claude/` module tree is included because it's the transport layer for Claude API calls. Key types:

- `ClaudeClient<S: TokenStorage>` -- Builder-pattern API client with streaming support
- `FileTokenStorage` -- Persists OAuth tokens to `~/.local/share/ttrpg-assistant/oauth-tokens.json`
- `OAuthFlow` -- PKCE authorization code flow for Anthropic

## How It Operates

### Extraction Path (Claude)

1. User selects a document for ingestion in the Library TUI view.
2. If the extraction provider is set to `Claude` (or kreuzberg fails on a scanned PDF), `ClaudeDocumentExtractor::extract()` is called.
3. The PDF is read, base64-encoded, and sent to Claude with a structured extraction system prompt.
4. For large PDFs, `extract_pages_parallel()` renders pages to PNG via `pdftoppm`, then processes them concurrently through Claude's vision API.
5. Output is an `ExtractedContent` struct with per-page text.

### Classification Path (TTRPG)

1. After extraction, text chunks pass through `TTRPGClassifier::classify()`.
2. The classifier uses regex patterns + vocabulary matching to tag each chunk with a `TTRPGElementType`.
3. Specialized parsers (`StatBlockParser`, `RandomTableParser`) extract structured data from tagged chunks.
4. `AttributeExtractor` enriches chunks with filterable metadata (damage types, creature types, conditions).
5. `ContentModeClassifier` labels chunks as Crunch/Fluff/Example, which drives search weight tuning.
6. `detect_game_system()` identifies the source game system to select the right vocabulary.

## Integration Points

- **Ingestion Pipeline** (`core/search_pipeline.rs`): Orchestrates the two-phase extract-then-chunk pipeline. Calls kreuzberg first, falls back to Claude extractor.
- **Semantic Chunker** (`ingestion/chunker.rs`): Uses `BoundaryScorer` to find optimal split points. Uses `ContentModeClassifier` to preserve context coherence.
- **Search Indexing** (`core/storage/ingestion.rs`): Structured metadata from classifiers becomes filterable attributes in SurrealDB/Meilisearch indexes.
- **Hybrid Search** (`core/search/hybrid.rs`): Content mode (crunch vs fluff) drives the semantic/keyword weight ratio -- rules get higher keyword weight, lore gets higher semantic weight.
- **NPC Generation** (`core/campaign/generation/npc_gen.rs`): Parsed stat blocks feed into NPC generation as reference data.
- **Query Preprocessing** (`core/preprocess/`): The vocabulary system's `expand_query()` and `correct_query_spelling()` are used to enhance search queries.

## BONES Mapping

Maps to the **StructuredExtractor port** in BONES (`.extract(prompt, output_type) -> ExtractionResult`). Key differences:

- BONES envisions an LLM-driven extractor (Instructor pattern) that returns typed Pydantic models. TTTTRPS uses **rule-based parsers** for TTRPG elements (faster, no LLM cost) plus Claude vision for raw text extraction.
- The TTRPG classifier pipeline is more specialized than BONES's generic `StructuredExtractor` -- it's domain-aware by design.
- The vocabulary system has no BONES equivalent -- it's a custom addition for TTRPG query intelligence.
