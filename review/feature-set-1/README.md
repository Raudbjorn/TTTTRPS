# Feature Set 1 — BONES Gaps Filled by TTTTRPS

This extraction maps 11 BONES architecture gaps/stubs to their working TTTTRPS implementations, organized into 8 architectural boundaries.

## Gap → Implementation Mapping

| # | BONES Gap | Status | What's Missing | TTTTRPS Solution | Subdir |
|---|-----------|--------|----------------|------------------|--------|
| 1 | `_FakeVectorStore` | Placeholder | Returns empty results; no real vector DB | SurrealDB with RocksDB + HNSW vector index | `vector-store/` |
| 2 | `_FakeEmbedder` | Placeholder | Returns random vectors; no real model | Ollama + OpenAI embedding providers with caching | `embedder/` |
| 3 | `_naive_chunk()` | Placeholder | `\n\n` splitting; no semantic awareness | TTRPG-aware semantic chunking with boundary scoring | `chunking/` |
| 4 | `ToolUseOrchestrator` | Stub | Config exists; no tool dispatch loop | **Partial** — tool-use types exist in providers but no standalone orchestrator (see note) |  |
| 5 | `VertexLLMClient` | Stub | `complete()` raises NotImplementedError | Full Gemini OAuth PKCE + streaming + tool use | `gemini-oauth/` |
| 6 | `InstructorExtractor` | Stub | `extract()` raises NotImplementedError | Rule-based TTRPG classifiers + vocabulary system | `structured-extraction/` |
| 7 | `LanceDBVectorStore` | Stub | Config exists; adapter not implemented | SurrealDB replaces all vector store adapters | `vector-store/` |
| 8 | `PgVectorStore` | Stub | Config exists; adapter not implemented | SurrealDB replaces all vector store adapters | `vector-store/` |
| 9 | `Reranker` / `CohereReranker` | Gap | Architecture shows it; no adapter | Hybrid score fusion (RRF) + query preprocessing | `hybrid-search/` |
| 10 | File upload / ingestion | Gap | Text-only `/ingest`; no PDF/EPUB/image | Multi-format extraction: kreuzberg + Claude vision + layout analysis | `document-extraction/` |
| 11 | Streaming responses | Gap | `stream_chat()` defined but unimplemented | Full streaming with cancellation, tracking, and OpenAI-compatible proxy | `streaming/` |

## File Counts

| Subdir | Files | BONES Gaps Covered |
|--------|------:|-----|
| `vector-store/` | 9 | #1 `_FakeVectorStore`, #7 `LanceDBVectorStore`, #8 `PgVectorStore` |
| `embedder/` | 4 | #2 `_FakeEmbedder` |
| `chunking/` | 4 | #3 `_naive_chunk()` |
| `structured-extraction/` | 17 | #6 `InstructorExtractor` |
| `hybrid-search/` | 8 | #9 `Reranker` |
| `document-extraction/` | 11 | #10 File upload / ingestion |
| `streaming/` | 7 | #11 Streaming responses |
| `gemini-oauth/` | 25 | #5 `VertexLLMClient` |
| **Total** | **85** | **10 of 11 gaps** |

## Note on ToolUseOrchestrator (#4)

TTTTRPS does **not** have a standalone tool-use orchestrator equivalent to BONES's `ToolUseOrchestrator`. However, tool-use infrastructure exists across multiple providers:

- **Claude**: `Tool`, `ToolChoice`, `ToolUseBlock` types in `oauth/claude/models.rs`
- **Gemini**: `Tool`, `FunctionDeclaration`, `ToolChoice` in `oauth/gemini/models/tools.rs`
- **Copilot**: `ToolCallInfo`, `OpenAITool`, `OpenAIToolCall` in `oauth/copilot/transform/`
- **Proxy**: `OpenAITool`, `OpenAIToolCall`, `OpenAIDeltaToolCall` in `core/llm/proxy.rs`
- **Meilisearch Chat**: `ToolCallInfo`, `ParsedToolCall`, `get_meilisearch_chat_tools()` in `core/search_chat/types.rs`

Each provider handles its own tool-use serialization and the Meilisearch chat module has tool dispatch for RAG search tools. But there is no unified orchestrator that:
1. Registers available tools
2. Dispatches tool calls from LLM responses
3. Feeds tool results back into the conversation loop

This remains a genuine gap. The pieces exist but aren't composed into a general-purpose orchestration layer.

## Architectural Decisions

### Why 8 subdirs (not 11)?

Three BONES gaps map to the same TTTTRPS component:
- `_FakeVectorStore`, `LanceDBVectorStore`, and `PgVectorStore` are all replaced by `vector-store/` (SurrealDB)

And one gap (`ToolUseOrchestrator`) has no standalone TTTTRPS equivalent — tool-use is distributed across providers.

### Overlap With Previous Extractions

Some files in this extraction also appear in earlier review directories:
- `embedder/` files are identical to `review/Embedder/`
- `structured-extraction/` files overlap with `review/StructuredExtractor/src/ingestion/ttrpg/`
- `streaming/` router files overlap with `review/llm-providers/src/core/llm/router/`
- `vector-store/` storage files overlap with `review/ingestion-embedding-pipeline/src/core/storage/`

This is intentional. Each feature-set-1 subdir is self-contained and answers a specific BONES gap question, regardless of what other extractions contain.
