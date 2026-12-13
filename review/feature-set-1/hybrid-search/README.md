# Hybrid Search

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| `Reranker` | Gap | `CohereReranker` in architecture but no adapter; `SearchType.hybrid` exists but fusion logic not implemented |

## What TTTTRPS Has Instead

A complete hybrid search implementation with score fusion, query expansion, spell correction, and synonym support. Rather than a two-stage retrieve-then-rerank pattern (BONES approach), TTTTRPS fuses vector and keyword scores directly.

### Score Fusion

`fusion.rs` implements Reciprocal Rank Fusion (RRF) for combining ranked result lists from different search backends. Configuration comes from the TTRPG vocabulary system (`fusion_config`), which provides domain-tuned weights.

### Hybrid Search Engine

`hybrid.rs` orchestrates the full hybrid pipeline:
1. Embed query text → vector search (HNSW cosine)
2. Expand query with synonyms → BM25 full-text search
3. Fuse results via RRF or weighted score combination
4. Return ranked, deduplicated results

### Query Intelligence

| Component | File | Purpose |
|-----------|------|---------|
| `SpellCorrector` | `spell_correction.rs` | SymSpell-based typo correction with TTRPG dictionary ("firball" → "fireball") |
| `QueryExpander` | `query_expansion.rs` | Expands terms using synonym groups and vocabulary ("damage" → "damage OR harm") |
| `SynonymMap` | `synonyms.rs` | Bidirectional synonym groups with TTRPG-specific defaults |
| `SearchDocument` | `models.rs` | Unified search result type with score, source, and highlights |
| `SearchClient` | `client.rs` | Client for executing searches against the storage layer |
| `query.rs` | Query building utilities for combining search terms |

## Key Files (8)

| File | Purpose |
|------|---------|
| `search/fusion.rs` | RRF score fusion algorithm |
| `search/hybrid.rs` | `HybridSearchEngine` — combines keyword + vector search |
| `search/query.rs` | Query building and term combination |
| `search/synonyms.rs` | `SynonymMap` — bidirectional synonym groups |
| `search/models.rs` | `SearchDocument` — unified search result type |
| `search/client.rs` | `SearchClient` — search execution client |
| `spell_correction.rs` | `SpellCorrector` — SymSpell typo correction |
| `query_expansion.rs` | `QueryExpander` — synonym-based query expansion |

## How It Differs From BONES

BONES envisions a **Reranker** port with a `CohereReranker` adapter:
1. Retrieve candidates via vector or keyword search
2. Rerank with a cross-encoder model (Cohere Rerank API)
3. Return top-K reranked results

TTTTRPS takes a different approach — **score fusion instead of reranking**:
- No external reranking API needed (no cost, no latency)
- Combines vector + keyword scores directly via RRF or weighted fusion
- Query preprocessing (typo correction + synonym expansion) improves recall before search
- Content-type-driven weight presets tune the semantic/keyword balance per query type

The tradeoff: a cross-encoder reranker would produce more precise relevance ordering, but TTTTRPS's approach is faster, free, and works offline.
