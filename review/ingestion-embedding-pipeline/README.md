# Ingestion-Embedding Pipeline

## What It Does

This extraction covers the full document-to-searchable-content pipeline: documents enter, get classified, chunked, embedded, stored, and then retrieved via hybrid search and RAG for LLM-grounded responses. In BONES terms, it combines five architecture components:

| BONES Component | TTTTRPS Implementation |
|---|---|
| **IngestionPolicy** | `ingest_chunks()` + `ingest_chunks_with_embeddings()` in `storage/ingestion.rs` |
| **Embedder protocol** | `EmbeddingProvider` trait + Ollama/OpenAI providers |
| **RAGPipeline builder** | `RagConfig` + `retrieve_rag_context()` in `storage/rag.rs` |
| **Content Classification** | `TTRPGClassifier` + 10 parsers/extractors in `ingestion/ttrpg/` |
| **RAGService** | `Services` struct (DI container) in `tui/services.rs` |

## Pipeline Flow

```
Document (PDF/EPUB/DOCX)
    |
    v
[1] EXTRACTION
    kreuzberg (local) or Claude vision API
    -> raw text per page
    |
    v
[2] CLASSIFICATION
    TTRPGClassifier -> StatBlock | RandomTable | Spell | ReadAloudText | ...
    ContentModeClassifier -> Crunch | Fluff | Example
    GameSystem detection -> DnD5e | PF2e | ...
    AttributeExtractor -> damage types, conditions, alignments
    |
    v
[3] CHUNKING
    BoundaryScorer -> semantic split points
    -> ChunkData { content, content_type, page_number, metadata }
    |
    v
[4] EMBEDDING
    EmbeddingProvider.embed_batch(chunks) -> Vec<Vec<f32>>
    (Ollama nomic-embed-text 768d default, or OpenAI text-embedding-3)
    |
    v
[5] INGESTION
    ingest_chunks_with_embeddings() -> SurrealDB
    - HNSW vector index on embedding column
    - BM25 full-text index on content column
    - Metadata: content_type, page_number, library_item_id
    |
    v
[6] QUERY PREPROCESSING
    User query -> normalize -> typo correction (SymSpell) -> synonym expansion
    -> ProcessedQuery { corrected_text (for embedding), expanded_terms (for BM25) }
    |
    v
[7] HYBRID SEARCH
    Vector search (HNSW cosine) + Full-text search (BM25)
    -> Score normalization (MinMax or ZScore) -> Weighted fusion
    HybridSearchConfig presets: for_rules (60% keyword), for_lore (70% semantic), balanced (50/50)
    |
    v
[8] RAG CONTEXT ASSEMBLY
    Top-K results -> format_context() with templates -> system_prompt + sources
    RagConfig: semantic_ratio, max_context_tokens, content_type weights
    |
    v
[9] LLM GENERATION
    System prompt (TTRPG DM assistant) + context + user query -> LLM response with citations
```

## Key Types

### Ingestion Layer

| Type | File | Purpose |
|------|------|---------|
| `ChunkData` | `storage/ingestion.rs` | Input struct: content, content_type, page_number, section_path, metadata |
| `ingest_chunks()` | `storage/ingestion.rs` | Bulk insert chunks (text only) |
| `ingest_chunks_with_embeddings()` | `storage/ingestion.rs` | Bulk insert chunks + pre-computed embeddings |
| `delete_library_chunks()` | `storage/ingestion.rs` | Remove all chunks for a library item |
| `update_chunk_embeddings()` | `storage/ingestion.rs` | Backfill embeddings for existing chunks |

### Storage Layer

| Type | File | Purpose |
|------|------|---------|
| `SurrealStorage` | `storage/surrealdb.rs` | Embedded SurrealDB with RocksDB persistence |
| `SCHEMA_V1` | `storage/schema.rs` | Table definitions, analyzers, HNSW + BM25 indexes |
| `SearchResult` | `storage/search.rs` | Search hit: content, score, source, highlights |
| `HybridSearchConfig` | `storage/search.rs` | Semantic/keyword weights, normalization, limits |
| `SearchFilter` | `storage/search.rs` | Filter by content_type, library_item, page range |
| `LibraryItem` | `storage/models.rs` | Document metadata (title, slug, game_system, status) |
| `StorageError` | `storage/error.rs` | Unified error type for all storage operations |

### RAG Layer

| Type | File | Purpose |
|------|------|---------|
| `RagConfig` | `storage/rag.rs` | Semantic ratio, max context tokens, content type weights |
| `RagContext` / `FormattedContext` | `storage/rag.rs` | Retrieved context with source attribution |
| `RagSource` | `storage/rag.rs` | Source metadata for citations |
| `retrieve_rag_context()` | `storage/rag.rs` | Full RAG retrieval: search + format + system prompt |
| `prepare_rag_context()` | `storage/rag.rs` | Prepare context without LLM generation |
| `build_system_prompt()` | `storage/rag.rs` | TTRPG-specialized system prompt with context injection |

### Query Preprocessing

| Type | File | Purpose |
|------|------|---------|
| `QueryPipeline` | `preprocess/pipeline.rs` | Orchestrates normalize -> correct -> expand |
| `ProcessedQuery` | `preprocess/pipeline.rs` | Output: corrected text + expanded terms + BM25 query |
| `TypoCorrector` | `preprocess/typo.rs` | SymSpell-based correction with custom TTRPG dictionary |
| `SynonymMap` | `preprocess/synonyms.rs` | Bidirectional TTRPG synonym groups |
| `DictionaryGenerator` | `preprocess/dictionary.rs` | Builds corpus dictionaries from indexed content |

### Content Classification

| Type | File | Purpose |
|------|------|---------|
| `TTRPGClassifier` | `ttrpg/classifier.rs` | Element type detection (StatBlock, RandomTable, Spell, ...) |
| `ContentModeClassifier` | `ttrpg/content_mode.rs` | Crunch vs Fluff vs Example classification |
| `StatBlockParser` | `ttrpg/stat_block.rs` | Creature stat block -> structured data |
| `RandomTableParser` | `ttrpg/random_table.rs` | Roll tables -> structured entries |
| `AttributeExtractor` | `ttrpg/attribute_extractor.rs` | Game-specific term extraction with confidence |
| `GameSystem` | `ttrpg/game_detector.rs` | Auto-detection of game system from text |
| `BoundaryScorer` | `ttrpg/boundary_scorer.rs` | Semantic split point quality scoring |
| `CrossReferenceExtractor` | `ttrpg/cross_reference.rs` | Page/chapter/table reference detection |
| `DiceExtractor` | `ttrpg/dice_extractor.rs` | Dice notation parsing (2d6+3, DC 15) |

### DI Wiring

| Type | File | Purpose |
|------|------|---------|
| `Services` | `tui/services.rs` | DI container holding all backend services |
| `Services::init()` | `tui/services.rs` | Startup wiring: config -> storage -> LLM -> services |
| `AppConfig` | `config.rs` | Top-level config from `~/.config/ttttrps/config.toml` |

## How It Operates

### Startup (`Services::init()`)

1. `SurrealStorage::new(path)` -- open/create RocksDB-backed SurrealDB, apply schema
2. `Database::new(path)` -- open legacy SQLite (migration period)
3. `QueryPipeline::new(config)` -- load typo correction dictionaries + synonym maps
4. `OllamaEmbeddings::new().health_check()` -- probe local Ollama; if unavailable, embeddings disabled
5. All other services (LLM router, personality, voice, etc.) initialized in parallel

### Ingestion Path

1. User adds a document in Library TUI view
2. Document extracted (kreuzberg or Claude vision)
3. Text classified by `TTRPGClassifier` -> element types assigned
4. `ContentModeClassifier` labels chunks as Crunch/Fluff/Example
5. `BoundaryScorer` finds optimal split points
6. Chunks created with metadata (content_type, page_number, game_system)
7. If embedding provider available: `embed_batch()` on all chunks
8. `ingest_chunks_with_embeddings()` writes to SurrealDB

### Query Path

1. User types a question in Chat TUI view
2. `QueryPipeline.process(query)` -> typo-corrected + synonym-expanded
3. Corrected text -> `embed()` -> query vector
4. `hybrid_search()` with content-type-appropriate config:
   - Rules queries: 60% keyword weight (exact terminology matters)
   - Lore queries: 70% semantic weight (conceptual similarity)
   - Session notes: 50/50 balanced
5. `retrieve_rag_context()` formats top-K results into system prompt
6. LLM generates response grounded in retrieved context with citations

### Content-Type-Driven Weights

The pipeline adjusts search behavior based on classified content type:

| Content Type | Semantic Ratio | Keyword Ratio | Rationale |
|---|---|---|---|
| `rules` | 0.4 | 0.6 | Exact rule text matters; "flanking" should match "flanking" |
| `fiction` | 0.7 | 0.3 | Narrative similarity; "dark lord" should match "evil overlord" |
| `session_notes` | 0.5 | 0.5 | Mix of mechanics and narrative |
| `homebrew` | 0.7 | 0.3 | Custom content, semantic matching preferred |

## Integration Points

- **LLM Router** (`core/llm/`): RAG pipeline feeds formatted context to `router.chat()` or `router.stream_chat()`
- **TUI Chat View** (`tui/views/chat.rs`): User-facing interface that triggers the query path
- **TUI Library View** (`tui/views/library.rs`): User-facing interface that triggers ingestion
- **Search Pipeline** (`core/search_pipeline.rs`): Higher-level orchestrator for the two-phase extract-then-chunk pipeline (not included -- it's a caller, not a dependency)
- **Personality System** (`core/personality/`): DM persona injection into the RAG system prompt
- **NPC Generation** (`core/campaign/generation/`): Uses RAG context to ground generated NPCs in source material

## BONES Mapping

| BONES | TTTTRPS | Difference |
|-------|---------|------------|
| `RAGService.query()` | `retrieve_rag_context()` -> LLM | TTTTRPS splits retrieval from generation |
| `RAGService.search()` | `hybrid_search()` | Direct equivalent |
| `RAGService.ingest()` | `ingest_chunks_with_embeddings()` | Direct equivalent |
| `RAGPipeline.with_llm().with_embedder().with_store()` | `RagConfig` + `Services` struct | Builder vs DI container |
| `IngestionPolicy` validate/dedup | SHA-256 dedup in ingestion pipeline | TTTTRPS also classifies content type |
| `fusion.reciprocal_rank_fusion` | Weighted score fusion in `hybrid_search()` | TTTTRPS uses MinMax/ZScore normalization instead of RRF |
| `SearchType` (keyword/semantic/hybrid) | `HybridSearchConfig` presets | Equivalent concept |
| Content classification metadata | `TTRPGClassifier` + `ContentModeClassifier` | TTTTRPS has richer TTRPG-specific classification |

### Beyond BONES

- **Query preprocessing** (typo correction + synonym expansion) has no BONES equivalent
- **Content-type-driven search weights** (rules vs lore vs notes) are TTTTRPS-specific
- **BoundaryScorer** for intelligent chunking split points
- **TTRPG-aware classification** (stat blocks, random tables, dice notation, cross-references)

## Recursion Boundary

The `Services` struct (DI container) imports every service in the application. This extraction includes services.rs and its **first-level** dependencies. Peer services that are not part of the ingestion/embedding/RAG pipeline (personality, voice, campaign, NPC, archetype, etc.) are included as single files for context but their deeper dependency trees are **not** followed. Those modules are covered by their own future review extractions or are already captured in `llm-providers/`, `Embedder/`, or `StructuredExtractor/`.

Unresolved deeper imports from included files:
- `session_manager.rs` -> `session/conditions`, `session/timeline`, `session/notes`
- `archetype/registry.rs` -> `wilysearch` engine
- `npc_gen/indexes.rs` -> `wilysearch` engine
- `personality/application.rs` -> `personality_base`, `llm` types
- `voice/manager.rs` -> `voice/providers`, `voice/cache`
- `assets.rs` -> `archetype/setting_pack`, `preprocess/config`
- `tui/events.rs` -> `database::{ChatMessageRecord, NpcConversation, NpcRecord}`
- `search_analytics.rs` -> `database` types
