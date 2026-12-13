# Vector Store

## BONES Gaps Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| `_FakeVectorStore` | Placeholder | Returns empty results; no real vector DB wired |
| `LanceDBVectorStore` | Stub | Config exists, adapter not implemented |
| `PgVectorStore` | Stub | Config exists, adapter not implemented |

## What TTTTRPS Has Instead

A fully operational embedded vector store via **SurrealDB with RocksDB persistence**. No external process required — the database runs in-process. It provides:

- **HNSW vector index** (768-dim default, cosine similarity) on the `chunk` table
- **BM25 full-text index** on the same table, enabling hybrid search without a separate search engine
- **Graph relations** via `npc_relation` for NPC relationship networks
- **Record links** for campaign/session/chat data

This is a single-binary solution that replaces what BONES envisions as three separate adapters (Fake, LanceDB, PgVector).

## Key Files (9)

| File | Purpose |
|------|---------|
| `surrealdb.rs` | `SurrealStorage` — thread-safe `Arc<Surreal<Db>>` wrapper, connection setup, RocksDB init |
| `schema.rs` | `SCHEMA_V1` — full DDL: tables, analyzers, HNSW + BM25 indexes, search functions |
| `search.rs` | `HybridSearchConfig`, `SearchFilter`, `SearchResult` — vector, fulltext, and hybrid search operations with configurable score normalization (MinMax/ZScore) |
| `ingestion.rs` | `ChunkData`, `ingest_chunks()`, `ingest_chunks_with_embeddings()` — bulk chunk insert with pre-computed embeddings |
| `rag.rs` | `RagConfig`, `retrieve_rag_context()`, `prepare_rag_context()` — RAG retrieval with TTRPG-specialized system prompts and source attribution |
| `models.rs` | `LibraryItem`, `Campaign`, `Session`, `NpcRecord` — domain models with SurrealDB record IDs |
| `error.rs` | `StorageError` — unified error enum for all storage operations |
| `migration.rs` | SQLite + Meilisearch data migration into SurrealDB |
| `mod.rs` | Module root with re-exports |

## How It Differs From BONES

BONES defines three vector store adapters behind a `VectorStore` protocol:
- `_FakeVectorStore` — returns empty (placeholder)
- `LanceDBVectorStore` — config exists, no adapter code
- `PgVectorStore` — config exists, no adapter code

TTTTRPS skips the protocol/adapter pattern entirely. `SurrealStorage` is the single implementation, used directly. The tradeoff: no pluggable backends, but also no adapter boilerplate and no external database to manage.

### Search Configuration

TTTTRPS goes further than a plain vector store — it has content-type-driven search weight presets:

| Content Type | Semantic Ratio | Keyword Ratio | Rationale |
|---|---|---|---|
| `rules` | 0.4 | 0.6 | Exact rule text matters |
| `fiction` | 0.7 | 0.3 | Narrative similarity |
| `session_notes` | 0.5 | 0.5 | Mix of mechanics and narrative |
| `homebrew` | 0.7 | 0.3 | Custom content |
