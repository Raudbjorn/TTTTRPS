# Embedder

## What It Does

The Embedder subsystem converts text into dense vector representations (embeddings) for semantic search. It defines a provider-agnostic `EmbeddingProvider` trait and ships two concrete implementations: **Ollama** (local, default) and **OpenAI** (API-based).

A `CachedEmbeddingProvider` decorator wraps any provider with an LRU cache (configurable size + TTL), avoiding redundant embedding calls for repeated text.

## Key Types

| Type | File | Purpose |
|------|------|---------|
| `EmbeddingProvider` (trait) | `embeddings.rs` | `embed()`, `embed_batch()`, `dimensions()`, `health_check()` |
| `EmbeddingConfig` | `embeddings.rs` | Provider selection, model, endpoint, API key, batch size |
| `EmbeddingCache` | `embeddings.rs` | LRU cache with TTL, `get_or_compute()` for lazy population |
| `CachedEmbeddingProvider` | `embeddings.rs` | Decorator that adds caching to any `EmbeddingProvider` |
| `OllamaEmbeddings` | `providers/ollama.rs` | Local Ollama instance (`nomic-embed-text` default, 768 dims) |
| `OpenAIEmbeddings` | `providers/openai.rs` | OpenAI API (`text-embedding-3-small` default, 1536 dims) |
| `create_provider()` | `providers/mod.rs` | Factory: config string -> `Arc<dyn EmbeddingProvider>` |

## How It Operates

1. At startup, `Services::init()` reads `EmbeddingConfig` from `config.toml` and calls `create_provider()` to instantiate the correct backend.
2. The provider is stored as `Option<Arc<dyn EmbeddingProvider>>` in the `Services` struct.
3. When a document is ingested, chunks are passed through `embed_batch()` to produce vectors that get stored alongside text in SurrealDB's HNSW index.
4. At query time, the user's search text is passed through `embed()` to produce a query vector for cosine-similarity search.

## Integration Points

- **Hybrid Search** (`core/search/hybrid.rs`): Calls `embed()` on the query, then runs both vector search and BM25 keyword search, fusing results with configurable weights.
- **Ingestion Pipeline** (`core/storage/ingestion.rs`): Calls `embed_batch()` on chunked documents before upserting into SurrealDB.
- **Query Preprocessing** (`core/preprocess/`): Typo-corrected text is fed to the embedder; the raw expanded text goes to BM25.
- **SurrealDB Storage** (`core/storage/surrealdb.rs`): Stores the resulting `Vec<f32>` in the `chunk` table's HNSW vector index (768-dim default).
- **LLM Providers**: The `LLMProvider` trait also has an `embeddings()` method, but the dedicated `EmbeddingProvider` trait is used for search to allow independent provider selection (e.g., Ollama embeddings + Claude LLM).

## BONES Mapping

Maps to the **Embedder port** in BONES (`embed()`, `embed_many()`). The `create_provider()` factory is analogous to the adapter registry pattern. No Voyage/Cohere adapters exist yet -- those are stubs in the BONES design.
