# Embedder

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| `_FakeEmbedder` | Placeholder | Returns random vectors; no real embedding model wired |

## What TTTTRPS Has Instead

Two production embedding providers behind an `EmbeddingProvider` trait, plus an LRU caching decorator:

- **OllamaEmbeddings** — Local inference via Ollama (`nomic-embed-text`, 768 dimensions). Default provider. No API key, no network dependency beyond localhost.
- **OpenAIEmbeddings** — OpenAI API (`text-embedding-3-small`, 1536 dimensions). Requires API key.
- **CachedEmbeddingProvider** — Decorator wrapping any provider with configurable LRU cache size + TTL. Avoids redundant API calls for repeated text.

## Key Files (4)

| File | Purpose |
|------|---------|
| `embeddings.rs` | `EmbeddingProvider` trait (`embed`, `embed_batch`, `dimensions`, `health_check`), `EmbeddingConfig`, `EmbeddingCache`, `CachedEmbeddingProvider` |
| `providers/mod.rs` | `create_provider()` factory: config string → `Arc<dyn EmbeddingProvider>` |
| `providers/ollama.rs` | `OllamaEmbeddings` — local Ollama HTTP client, batch embedding, health probe |
| `providers/openai.rs` | `OpenAIEmbeddings` — OpenAI API client with batch support |

## How It Differs From BONES

BONES has `_FakeEmbedder` that returns `[random() for _ in range(dim)]`. TTTTRPS has two working providers with:

- **Health checking** at startup (probe Ollama availability; graceful degradation if unavailable)
- **Batch embedding** for ingestion (process all chunks at once, not one-by-one)
- **Caching** with TTL to avoid redundant API calls during iterative querying
- **Provider selection** via config — choose Ollama or OpenAI without code changes
