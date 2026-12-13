# External Codebase Analysis: Meilisearch Infrastructure Stack

Analysis of three related codebases that form the Meilisearch search infrastructure layer for the TTRPG assistant project. These are examined in-place (not copied into this directory) because they are full codebases, not feature closures.

## Codebase Relationship Map

```
meilisearch (upstream)
  github.com/meilisearch/meilisearch  v1.34.2
       |
       | fork (7 commits ahead)
       v
  meili-dev                                       STANDALONE EXPERIMENT
  /mnt/mrgr/dev/meili-dev/                        /mnt/mrgr/dev/meilisearch-lib-standalone/
  branch: feat/anthropic-chat-completion           (not a git repo, 368 lines)
  remote: Raudbjorn/meilisearch                    |
       |                                           | Minimal wrapper around milli
       | contains as subdirectory                   | engine for embedded use.
       v                                           | Predates meilisearch-lib crate.
  meili-dev/TTTRPS/                                |
  branch: main                                     v
  remote: Raudbjorn/TTTRPS                    SUPERSEDED by meilisearch-lib
       |                                      in meili-dev/crates/meilisearch-lib/
       | same repo, different branch          (37 files, 12,971 lines)
       v
  TTRPS-meili-migration
  /mnt/mrgr/dev/TTRPS-meili-migration/
  branch: feat/unified-meilisearch-migration
  remote: Raudbjorn/TTTRPS
       |
       | embeds meili-dev fork as subdir
       | adds SurrealDB unified storage
       | migrates all indexes to meilisearch-lib
       |
       v
  TTTTRPS (current repo)
  /home/svnbjrn/dev/TTTTRPS/
  branch: main
  Fully migrated: SurrealDB only, no Meilisearch
```

**Evolution timeline:**
1. `meilisearch-lib-standalone` -- early experiment (368 lines, Feb 2022). Proof of concept for embedding milli engine directly.
2. `meili-dev` -- fork of Meilisearch v1.34.2 with Anthropic Claude chat completions added. Contains TTTRPS on `main` branch.
3. `TTRPS-meili-migration` -- TTTRPS on `feat/unified-meilisearch-migration` branch. Embeds the meili-dev fork, migrates all index operations from meilisearch-sdk (HTTP client) to meilisearch-lib (embedded library), adds SurrealDB unified storage.
4. `TTTTRPS` (current) -- fully migrated to SurrealDB. No Meilisearch dependency.

---

## 1. meili-dev -- Custom Meilisearch Fork

**Path:** `/mnt/mrgr/dev/meili-dev/`
**Branch:** `feat/anthropic-chat-completion`
**Remote:** `Raudbjorn/meilisearch` (fork of `meilisearch/meilisearch`)
**Base version:** Meilisearch v1.34.2

### What It Is

A fork of Meilisearch with **two custom additions**:
1. **Anthropic Claude chat completions** -- adds Claude as a chat provider alongside OpenAI/Azure/Mistral/vLLM
2. **meilisearch-lib** -- an embedded SDK crate for programmatic access without HTTP

### Scale

| Component | Files | Lines |
|-----------|------:|------:|
| Meilisearch crates | 659 | 245,969 |
| TTTRPS app (subdirectory) | 519 | 225,846 |
| **Total Rust** | **1,178** | **471,815** |

### Custom Commits (7 ahead of upstream)

```
a862b037b tests fixed
d06d35612 feat(lib): add meilisearch-lib embedded library with SDK-style tests
ac3cbddea chore: remove planning/ from version control
345c8cfe4 feat(chat): enhance Anthropic streaming and tool call handling
a7609006c chore: integrate mini-dashboard as monorepo subdir
1ed5c761e fix(chat): add Anthropic to settings API and fix streaming panic
bb39d21a8 feat(chat): add Anthropic Claude API support for chat completions
```

### Custom Addition 1: Anthropic Chat Completions (5,324 lines)

**Location:** `/crates/meilisearch/src/routes/chats/`

| File | Lines | Purpose |
|------|------:|---------|
| `anthropic.rs` | 2,906 | Anthropic Claude streaming implementation with tool call conversion (OpenAI format <-> Anthropic format). Comments indicate it was ported from claude-gate's Go implementation |
| `chat_completions.rs` | 1,253 | Chat completions REST endpoint -- dispatches to provider |
| `settings.rs` | 289 | Chat provider configuration API |
| `errors.rs` | 252 | Error handling for chat routes |
| `utils.rs` | 253 | Helper functions |
| `chat_completion_analytics.rs` | 135 | Usage tracking |
| `config.rs` | 96 | Provider configuration validation |
| `mod.rs` | 140 | Module root |

**Chat providers supported:**

| Provider | Source | Status |
|----------|--------|--------|
| OpenAI (GPT-4, GPT-4o) | Upstream Meilisearch | Built-in |
| Azure OpenAI | Upstream Meilisearch | Built-in |
| Mistral | Upstream Meilisearch | Built-in |
| vLLM (local) | Upstream Meilisearch | Built-in |
| **Anthropic Claude** | **Custom fork addition** | **New** |

**What Anthropic chat completions enables:**
Meilisearch's chat API lets you send a user question + tool definitions. Meilisearch auto-searches its indexes and returns results as tool call responses. The LLM then generates a grounded answer with citations. Adding Anthropic means the DM assistant can use Claude (not just OpenAI) as the reasoning engine for RAG-powered search.

### Custom Addition 2: meilisearch-lib (12,971 lines)

**Location:** `/crates/meilisearch-lib/`

| File | Lines | Purpose |
|------|------:|---------|
| `lib.rs` | 1,337 | `MeilisearchLib` -- embedded Meilisearch instance manager. Creates indexes, manages tasks, handles shutdown |
| `index.rs` | 2,421 | Index operations: create, update settings, add/delete documents, search, facets |
| `error.rs` | 487 | Error types wrapping milli/index-scheduler errors |
| `models.rs` | 1,847 | API types: SearchQuery, SearchResult, IndexSettings, FacetDistribution |
| `tasks.rs` | 892 | Task management: wait for completion, poll status |
| `chat/` | ~2,500 | Chat completions via embedded library (mirrors HTTP API) |
| `tests/` | ~3,487 | SDK-style integration tests |

**Why this exists:**
The TTTRPS app previously used `meilisearch-sdk` (an HTTP client) to talk to a separate Meilisearch server process. `meilisearch-lib` eliminates that network hop by embedding the Meilisearch engine directly in the Rust binary. The TTTRPS app calls `meilisearch_lib::MeilisearchLib::new(path)` instead of connecting to `http://localhost:7700`.

### Vendored External Crates

**Location:** `/external-crates/`

| Crate | Purpose |
|-------|---------|
| `async-openai` | OpenAI API client with custom modifications for Meilisearch chat |
| `reqwest-eventsource` | SSE streaming support for reqwest |

---

## 2. TTRPS-meili-migration -- Unified Migration Branch

**Path:** `/mnt/mrgr/dev/TTRPS-meili-migration/`
**Branch:** `feat/unified-meilisearch-migration`
**Remote:** `Raudbjorn/TTTRPS`

### What It Is

The TTTRPS Tauri+Leptos desktop app on a migration branch that:
1. **Embeds the meili-dev fork** as a subdirectory (replacing the separate Meilisearch server)
2. **Migrates all Meilisearch operations** from `meilisearch-sdk` (HTTP) to `meilisearch-lib` (embedded)
3. **Adds SurrealDB** as a unified storage backend (replacing SQLite for persistence)

### Scale

| Component | Files | Lines | Notes |
|-----------|------:|------:|-------|
| Backend (Rust) | 547 | 240,621 | Core + commands + ingestion + OAuth + database |
| Frontend (Leptos) | 140 | 53,136 | WASM components, services, bindings |
| Embedded Meilisearch | 641 | 238,121 | Full meili-dev fork |
| **Total** | **1,328** | **531,878** | |

### Migration-Specific Code

**Recent commits (the migration work):**
```
6003ed1 feat(archetype): migrate ArchetypeIndexManager to meilisearch-lib
9b65274 feat(npc): migrate NPC indexes from meilisearch-sdk to meilisearch-lib
77776b8 feat(personality): migrate PersonalityIndexManager to meilisearch-lib
cb805b4 feat(campaign): migrate MeilisearchCampaignClient to meilisearch-lib
dc1aa8f feat(chat): migrate chat workspace configuration to meilisearch-lib
fee3dd2 feat: embedded Meilisearch infrastructure + SurrealDB storage
```

**SurrealDB Unified Storage** (`src-tauri/src/core/storage/`, 9 files, 7,190 lines):

| File | Lines | Purpose |
|------|------:|---------|
| `search.rs` | 2,054 | Hybrid search (BM25 full-text + HNSW 768-dim vectors with configurable weights) |
| `migration.rs` | 1,285 | Resumable migration from SQLite + Meilisearch to SurrealDB (table-by-table with validation) |
| `rag.rs` | 1,089 | RAG context retrieval and formatting for LLM queries |
| `models.rs` | 944 | SurrealDB record types |
| `ingestion.rs` | 857 | Chunk insertion with embeddings |
| `surrealdb.rs` | 398 | `SurrealStorage` wrapper (embedded RocksDB, no external process) |
| `schema.rs` | 334 | Idempotent SurrealQL schema: BM25 analyzers with stemming, HNSW indexes (768 dim, COSINE) |
| `error.rs` | 149 | Error types |
| `mod.rs` | 80 | Module root |

**Migration strategy:**
```
BEFORE (3 systems):
  SQLite          -- campaigns, sessions, NPCs, chat, settings
  Meilisearch     -- full-text indexes, document chunks
  Embedding store -- vector embeddings (separate)

AFTER (1 system):
  SurrealDB (RocksDB)
    -- All persistence (campaigns, sessions, NPCs, chat, settings)
    -- BM25 full-text search (built-in analyzers)
    -- HNSW vector indexes (768-dim, COSINE)
    -- Graph queries for NPC relationships
```

### What's Different From meili-dev/TTTRPS

| Aspect | meili-dev/TTTRPS (main) | TTRPS-meili-migration |
|--------|------------------------|----------------------|
| Branch | `main` | `feat/unified-meilisearch-migration` |
| Meilisearch client | `meilisearch-sdk` (HTTP) | `meilisearch-lib` (embedded) |
| Persistence | SQLite only | SQLite + SurrealDB (dual-write during migration) |
| SurrealDB storage | Not present | 9 files, 7,190 lines |
| Meilisearch embedding | Not embedded | Embedded as `meili-dev/` subdirectory |
| Backend LOC | 225,846 | 240,621 (+14,775 for storage layer + migrations) |

### Frontend (Leptos, 140 files, 53,136 lines)

5-panel grid layout (rail, sidebar, main, info, footer) with:
- Chat interface with LLM streaming
- Document library with ingestion UI
- Campaign creation wizard
- Session management with combat tracker
- Character/NPC/Location generation forms
- Relationship graph visualization
- Voice/TTS configuration
- Analytics dashboard
- Settings with OAuth provider management

---

## 3. meilisearch-lib-standalone -- Early Prototype

**Path:** `/mnt/mrgr/dev/meilisearch-lib-standalone/`
**Not a git repo** (standalone extracted library)
**Created:** Feb 2022

### What It Is

A minimal 368-line Rust wrapper around the `milli` search engine core, providing an embedded/serverless API for Meilisearch. This was the **proof of concept** that eventually became the full `meilisearch-lib` crate (12,971 lines) in meili-dev.

### Source Files

| File | Lines | Purpose |
|------|------:|---------|
| `meilisearch.rs` | 126 | `Meilisearch` struct: thread-safe index management (`Arc<RwLock<HashMap>>`), lazy-loading from disk, optional `VectorStore` attachment |
| `index.rs` | 129 | `Index` struct: document ingestion (JSON), full-text search (configurable limits), vector search (requires VectorStore) |
| `vector.rs` | 61 | `VectorStore` trait: pluggable vector backend with `add_documents()`, `search()`, `dimensions()`. `NoOpVectorStore` for testing. `RoaringBitmap` filtering |
| `error.rs` | 23 | Error types: Milli, Heed (LMDB), IO, JSON, domain-specific (IndexNotFound, IndexAlreadyExists) |
| `options.rs` | 18 | `MeilisearchOptions`: db_path (default "data.ms"), max_index_size (100GB), max_task_db_size (10GB) |
| `lib.rs` | 11 | Module re-exports |

### Relationship to meilisearch-lib

| Aspect | meilisearch-lib-standalone | meili-dev/meilisearch-lib |
|--------|---------------------------|--------------------------|
| Lines | 368 | 12,971 |
| Files | 6 | 37 |
| Features | Search + vector store trait | Search + settings + tasks + chat + facets + deletion |
| Tests | None | 3,487 lines of integration tests |
| Chat completions | No | Yes |
| Task management | No | Yes (async polling, wait-for-completion) |
| Index settings | No | Yes (filterable/sortable/searchable attributes, synonyms, stop words) |
| Status | **Superseded** | **Active** |

The standalone library validated the concept of embedding milli directly. The full `meilisearch-lib` crate was then built with proper task management, settings API, chat completions, and comprehensive tests.

---

## Cross-Codebase Analysis

### Total Scale

| Codebase | Rust Files | Rust Lines | Role |
|----------|----------:|----------:|------|
| meili-dev (Meilisearch fork) | 659 | 245,969 | Search engine + Anthropic chat + embedded SDK |
| meili-dev/TTTRPS (app, main branch) | 519 | 225,846 | TTRPG assistant (pre-migration) |
| TTRPS-meili-migration (app, migration branch) | 547 + 641 | 240,621 + 238,121 | TTRPG assistant + embedded Meilisearch |
| meilisearch-lib-standalone | 6 | 368 | Superseded prototype |
| TTTTRPS (current repo, TUI) | ~250 | ~50,000 | Current active codebase (SurrealDB only) |

### What Each Codebase Contributes

**meili-dev** provides:
- Anthropic Claude as a chat completion provider (the only fork addition that matters for BONES)
- `meilisearch-lib` embedded SDK (the library API that TTRPS-meili-migration consumes)
- The full Meilisearch search engine as an embeddable Rust library

**TTRPS-meili-migration** provides:
- The complete TTRPG assistant with all features from feature-set-4 (archetype registry, campaign generation, personality blending, etc.)
- SurrealDB unified storage as the migration target
- The Leptos frontend (53K lines) -- the only place the UI code lives
- The embedded Meilisearch integration (eliminating the separate server process)

**meilisearch-lib-standalone** provides:
- Historical context only -- this was the proof of concept
- The `VectorStore` trait design that influenced the final meilisearch-lib

### What's Unique to Each (Not in TTTTRPS)

| Feature | meili-dev | TTRPS-meili-migration | meilisearch-lib-standalone |
|---------|-----------|----------------------|---------------------------|
| Anthropic chat completions in Meilisearch | Yes (5,324 lines) | Inherited | No |
| Embedded meilisearch-lib SDK | Yes (12,971 lines) | Inherited | Prototype (368 lines) |
| Leptos frontend (WASM) | Yes (via TTTRPS subdir) | Yes (53,136 lines) | No |
| SurrealDB storage layer | No | Yes (7,190 lines) | No |
| Meilisearch-to-SurrealDB migration | No | Yes (1,285 lines) | No |
| SDK-to-lib migration (all indexes) | No | Yes (5 commits) | No |
| VectorStore trait abstraction | No | No | Yes (61 lines) |

### What's Already in TTTTRPS (Current Repo)

The current TTTTRPS repo has completed the migration. It contains:
- SurrealDB as the sole storage backend (inherited from TTRPS-meili-migration)
- All core features (personality, archetype, campaign, etc.) ported to TUI
- No Meilisearch dependency at all
- No Leptos frontend (replaced by ratatui TUI)

### What BONES Could Learn From These Codebases

1. **meili-dev's Anthropic integration** -- If BONES wants to use Meilisearch's built-in chat API with Claude, this fork shows exactly how (5,324 lines of Anthropic-specific streaming + tool call conversion)
2. **meilisearch-lib** -- If BONES wants to embed Meilisearch rather than running a separate server, this 12,971-line SDK is the way (eliminates network hop, single binary deployment)
3. **SurrealDB migration** -- If BONES ever wants to consolidate SQLite + external search into one embedded DB, the migration.rs (1,285 lines) shows how to do resumable, validated table-by-table migration
4. **Leptos frontend patterns** -- 53K lines of reactive WASM UI for TTRPG workflows (campaign wizard, combat tracker, relationship graph, analytics dashboard)
