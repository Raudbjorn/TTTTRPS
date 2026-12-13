# Feature Set 5: MDMAI — Python MCP Server, Enterprise AI Infrastructure, Multi-Platform Desktop

Comprehensive extraction and BONES gap analysis of the MDMAI codebase (`/mnt/mrgr/dev/MDMAI/`), a Python-first implementation of the TTRPG assistant that uses the Model Context Protocol (MCP) as its core architecture, with a FastAPI WebSocket bridge and a Tauri+SvelteKit desktop application.

## MDMAI Architecture Overview

```
                           ┌─────────────────────────┐
                           │  Claude Desktop / CLI    │
                           │  (MCP Client)            │
                           └────────┬────────────────┘
                                    │ stdio JSON-RPC 2.0
                                    │
                           ┌────────▼────────────────┐
                           │  FastMCP Server          │
                           │  src/main.py (969 lines) │
                           │  30+ @mcp.tool() exports │
                           └────────┬────────────────┘
                                    │
            ┌───────────┬───────────┼───────────┬──────────────┐
            │           │           │           │              │
     ┌──────▼──────┐ ┌──▼────┐ ┌───▼────┐ ┌───▼─────┐ ┌─────▼──────┐
     │ai_providers/│ │search/│ │session/│ │campaign/│ │character_  │
     │ 11 files    │ │10 file│ │4 files │ │6 files  │ │generation/ │
     │  4,786 LOC  │ │5,225  │ │1,537   │ │2,554    │ │10 files    │
     └──────┬──────┘ └───────┘ └────────┘ └─────────┘ │8,797 LOC   │
            │                                          └────────────┘
     ┌──────▼──────────────────────────────┐
     │  Enterprise Infrastructure Layer    │
     │                                     │
     │  security/      3 files   1,873 LOC │
     │  context/      14 files  10,119 LOC │
     │  model_sel/    11 files   7,432 LOC │
     │  performance/  11 files   5,383 LOC │
     └────────────────────────────────────┘
            │
     ┌──────▼──────────────────────────────┐
     │  Bridge Layer (WebSocket/SSE)       │
     │  bridge/   8 files   2,812 LOC      │
     │  FastAPI server + MCP subprocess    │
     └────────────────────────────────────┘
```

## Scale

| Layer | Files | Lines | Language |
|-------|------:|------:|----------|
| Python MCP Server (src/) | 230 | 134,553 | Python |
| Web Frontend (frontend/) | 80 | 22,775 | TypeScript/Svelte |
| Desktop Frontend (desktop/frontend/src/) | 15 | 2,562 | TypeScript/Svelte |
| Desktop Backend (desktop/frontend/src-tauri/src/) | 45 | 29,459 | Rust |
| Tests | ~100 | 41,989 | Python/TS/Rust |
| **Total** | **~470** | **~231,338** | |

---

## Subdirectories

### 1. ai-provider-infrastructure/ (11 files, 4,786 lines)

The relevant subset of MDMAI's AI provider layer — provider abstraction, circuit breaker routing with failover, the three provider implementations, and unified streaming. The original module was 58 files / 34,663 lines but most of it (enterprise router, SLA monitoring, load balancing, cost tracking, rate limiting, metrics dashboards, credential encryption, MCP wrappers, analytics) is multi-tenant/SaaS infrastructure irrelevant to a single-user local app and was trimmed.

**Source:** `src/ai_providers/` (filtered)

| File | Lines | Purpose |
|------|------:|---------|
| `base_provider.py` | 462 | `BaseAIProvider` abstract class, `ProviderType` enum (Anthropic/OpenAI/Google/Azure/Cohere/Local), error hierarchy |
| `abstract_provider.py` | 389 | Extended abstract interface with streaming, embeddings, tool calls |
| `provider_router.py` | 1,047 | `ProviderRouter` — circuit breaker pattern (CLOSED/OPEN/HALF_OPEN), automatic failover, provider stats |
| `fallback_manager.py` | 756 | `FallbackManager` — multi-tier fallback chains with configurable retry policies |
| `anthropic_provider_auth.py` | 834 | Anthropic Claude provider with streaming, system prompts, tool use |
| `openai_provider_auth.py` | 756 | OpenAI provider with chat completions, embeddings, function calling |
| `google_provider_auth.py` | 623 | Google Gemini provider with content generation, streaming |
| `streaming_manager.py` | 445 | Unified streaming across providers |
| `base_streaming.py` | ~200 | Streaming base class |
| `error_handler.py` | 267 | Error classification and retry logic |
| `models.py` | 456 | `AIRequest`, `AIResponse`, `StreamingChunk`, `ProviderSelection`, `ModelSpec` |

**Key abstractions:**

```python
# Circuit breaker states
class CircuitState(Enum):
    CLOSED = "closed"       # Normal operation
    OPEN = "open"           # Requests blocked after failure_threshold
    HALF_OPEN = "half_open" # Testing if provider recovered

@dataclass
class CircuitBreakerConfig:
    failure_threshold: int = 5    # Failures to trigger OPEN
    recovery_timeout: int = 60    # Seconds before HALF_OPEN
    success_threshold: int = 3    # Successes to return to CLOSED

# Error hierarchy
ProviderError
  ├── ProviderAuthenticationError
  ├── ProviderRateLimitError
  ├── ProviderTimeoutError
  ├── ProviderQuotaExceededError
  ├── ProviderInvalidRequestError
  └── NoAvailableProvidersError
```

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Provider routing | `ProviderRouter` with circuit breaker + `FallbackManager` | `llm/router/` (8 files, ~1,500 lines) |
| Circuit breaker | Full 3-state per-provider circuit breaker | Basic health checks |
| Fallback | Multi-tier fallback chains with retry | Single fallback |
| Providers | Anthropic, OpenAI, Google | Claude, Gemini, OpenAI, Ollama |
| Streaming | Unified cross-provider streaming manager | Per-provider streaming |
| Error hierarchy | 6 typed exceptions with retry_after | `thiserror` enum |

---

### 2. enterprise-security/ (3 files, 1,873 lines)

The relevant subset of MDMAI's security module — input validation, rate limiting, and audit logging. The original module was 21 files / 12,160 lines but most of it (RBAC, JWT, Redis sessions, credential rotation, process sandboxing) is overengineered for a single-user local app and was trimmed.

**Source:** `src/security/` (filtered)

| File | Lines | Purpose |
|------|------:|---------|
| `input_validator.py` | 834 | `InputValidator` — SQL/command injection detection, path traversal prevention, XSS sanitization |
| `rate_limiter.py` | 523 | `RateLimiter` — per-operation rate limiting with configurable strategies (token bucket + sliding window) |
| `security_audit.py` | 612 | `SecurityAuditTrail` — event logging, report generation, retention policies |

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Input validation | SQL/XSS/command injection detection | `input_validator.rs` (basic) |
| Rate limiting | Per-operation with strategies | Not implemented |
| Audit trail | Event logging + retention + reports | `audit.rs` (basic) |

---

### 3. context-management/ (14 files, 10,119 lines)

Context persistence, versioning, real-time synchronization, provider-agnostic translation, and compression. Designed for multi-user collaborative TTRPG sessions with PostgreSQL + Redis backends.

**Source:** `src/context/`

| File | Lines | Purpose |
|------|------:|---------|
| `context_manager.py` | 834 | `ContextManager` — orchestrator integrating persistence, sync, translation, validation, versioning |
| `models.py` | 756 | `Context`, `ConversationContext`, `SessionContext`, `CollaborativeContext`, `ContextVersion`, `ContextDiff` |
| `persistence.py` | 912 | `ContextPersistenceLayer` — PostgreSQL-backed context storage with JSONB |
| `synchronization.py` | 834 | `ContextSyncManager` + `EventBus` — Redis pub/sub real-time sync |
| `translation.py` | 623 | `ContextTranslator` + `ProviderAdapter` — convert context between provider formats (Anthropic/OpenAI/Google) |
| `validation.py` | 534 | `ContextValidator` — schema validation, size limits, content checks |
| `versioning.py` | 567 | `ContextVersionManager` — version history, diff computation, rollback |
| `serialization.py` | 445 | `ContextSerializer` + `ContextCompressor` — JSON/msgpack serialization, zstd compression |
| `config.py` | 312 | Context configuration (limits, TTL, sync intervals) |
| `api.py` | 423 | REST API endpoints for context operations |
| `integration.py` | 378 | Integration with campaign/session/character systems |
| `provider_router_context_manager.py` | 456 | Context-aware provider routing |
| `provider_router_performance_optimization.py` | 389 | Performance-optimized context retrieval |

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Context storage | PostgreSQL + Redis | SurrealDB (embedded) |
| Multi-user sync | Redis pub/sub real-time sync | Not implemented (single-user TUI) |
| Context versioning | Full version history + rollback | Not implemented |
| Provider translation | Anthropic ↔ OpenAI ↔ Google format conversion | Not implemented (per-provider context) |
| Compression | zstd + msgpack serialization | Not implemented |
| Context types | Conversation, Session, Collaborative | Implicit in session state |

---

### 4. model-selection/ (11 files, 7,432 lines)

Intelligent model selection system: task categorization, performance benchmarking, A/B testing, preference learning, context-aware selection, and decision trees.

**Source:** `src/model_selection/`

| File | Lines | Purpose |
|------|------:|---------|
| `intelligent_model_selector.py` | 1,123 | `IntelligentModelSelector` — main orchestrator with 7 selection modes |
| `task_categorizer.py` | 756 | `TaskCategorizer` — classifies TTRPG tasks (WorldBuilding, CombatResolution, NPCDialogue, RulesLookup, etc.) with complexity and latency requirements |
| `ab_testing.py` | 923 | `ABTestingFramework` — statistical A/B tests with significance testing (scipy), 6 experiment types |
| `performance_profiler.py` | 678 | `PerformanceBenchmark` — per-model latency/quality/cost profiling |
| `model_optimizer.py` | 612 | `ModelOptimizer` — optimization algorithms (balanced, cost-first, quality-first, latency-first) |
| `preference_learner.py` | 567 | `PreferenceLearner` — learns user model preferences from feedback |
| `context_aware_selector.py` | 534 | `ContextAwareSelector` — session phase / campaign genre aware selection |
| `decision_tree.py` | 489 | `ModelSelectionDecisionTree` — rule-based model scoring |
| `config/` | ~750 | Configuration files for model capabilities and pricing |

**Selection modes:**

```python
class SelectionMode(Enum):
    AUTOMATIC = "automatic"           # Fully automatic
    DECISION_TREE = "decision_tree"   # Rule-based
    OPTIMIZATION = "optimization"     # Algorithm-based
    USER_PREFERENCE = "user_preference"  # User-driven
    CONTEXT_AWARE = "context_aware"   # Context-driven
    AB_TEST = "ab_test"               # A/B testing
    HYBRID = "hybrid"                 # Combined

class TTRPGTaskType(Enum):
    WORLD_BUILDING = "world_building"
    COMBAT_RESOLUTION = "combat_resolution"
    NPC_DIALOGUE = "npc_dialogue"
    RULES_LOOKUP = "rules_lookup"
    STORY_NARRATION = "story_narration"
    CHARACTER_CREATION = "character_creation"
    ENCOUNTER_DESIGN = "encounter_design"
    LORE_GENERATION = "lore_generation"
```

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Model selection | 7 selection modes with orchestrator | `llm/model_selector.rs` (basic) |
| Task categorization | 8 TTRPG task types with complexity scoring | Not implemented |
| A/B testing | Full framework with statistical significance | Not implemented |
| Preference learning | Learns from user feedback | Not implemented |
| Context-aware | Session phase + campaign genre awareness | Not implemented |
| Decision trees | Rule-based scoring with configurable weights | Not implemented |
| Performance profiling | Per-model latency/quality/cost benchmarks | Basic health checks |

---

### 5. performance-system/ (11 files, 5,383 lines)

Caching, parallel processing, database optimization, and performance monitoring.

**Source:** `src/performance/`

| File | Lines | Purpose |
|------|------:|---------|
| `cache_manager.py` | 756 | `GlobalCacheManager` — multi-tier caching (memory + disk) with TTL |
| `cache_system.py` | 623 | `CacheSystem` — LRU + LFU eviction, cache warming |
| `cache_config.py` | 312 | Cache configuration (sizes, TTLs, eviction policies) |
| `cache_invalidator.py` | 356 | Event-driven cache invalidation |
| `result_cache.py` | 289 | Search/query result caching |
| `parallel_processor.py` | 534 | `ParallelProcessor` — bounded concurrent task execution |
| `parallel_mcp_tools.py` | 423 | MCP tools for parallel operations |
| `database_optimizer.py` | 456 | ChromaDB query optimization |
| `performance_monitor.py` | 389 | Runtime performance metrics |
| `mcp_tools.py` | 245 | MCP tool registration for cache operations |

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Caching | Multi-tier (memory + disk), LRU + LFU | Not implemented (SurrealDB handles) |
| Parallel processing | Bounded concurrent executor | `tokio::spawn` (Rust async) |
| Database optimization | ChromaDB query tuning | SurrealDB built-in indexing |
| Performance monitoring | Runtime metrics dashboard | Basic logging |

---

### 6. search-system/ (10 files, 5,225 lines)

Hybrid search engine (ChromaDB vectors + BM25 keyword), query processing, analytics, and auto-completion.

**Source:** `src/search/`

| File | Lines | Purpose |
|------|------:|---------|
| `search_service.py` | 834 | `SearchService` — main search orchestrator |
| `hybrid_search.py` | 756 | `HybridSearchEngine` — ChromaDB semantic + BM25 keyword with weighted fusion |
| `query_processor.py` | 623 | Query parsing, normalization, expansion |
| `query_completion.py` | 456 | Type-ahead query suggestions |
| `query_clarification.py` | 389 | Ambiguous query detection and clarification |
| `search_analytics.py` | 534 | Search usage analytics and relevance metrics |
| `index_persistence.py` | 423 | BM25 index serialization/deserialization |
| `cache_manager.py` | 356 | Search result caching |
| `error_handler.py` | 267 | Search error handling |

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Search engine | ChromaDB + BM25 (rank_bm25 crate) | SurrealDB BM25 + HNSW vectors |
| Query processing | Parse + normalize + expand | `preprocess/` pipeline (SymSpell + synonyms) |
| Query completion | Type-ahead suggestions | Not implemented |
| Query clarification | Ambiguity detection | Not implemented |
| Search analytics | Usage + relevance metrics | `search_analytics.rs` (basic) |
| Index persistence | BM25 index serialization | SurrealDB handles natively |

---

### 7. mcp-bridge/ (9 files + 3 root files, 3,862 lines)

FastAPI WebSocket/SSE bridge between web clients and the MCP stdio server. Manages MCP subprocess lifecycle, translates between HTTP and JSON-RPC protocols.

**Source:** `src/bridge/` + `src/main.py` + `src/bridge_server.py` + `src/mcp_server.py`

| File | Lines | Purpose |
|------|------:|---------|
| `bridge_server.py` (bridge/) | 812 | `BridgeServer` — FastAPI app with WebSocket + SSE endpoints, rate limiting |
| `mcp_process_manager.py` | 623 | `MCPProcessManager` — subprocess lifecycle (start/stop/restart), health checks |
| `session_manager.py` | 456 | `BridgeSessionManager` — client session tracking, timeout management |
| `protocol_translator.py` | 389 | `MCPProtocolTranslator` — client format → MCP JSON-RPC 2.0 conversion |
| `models.py` | 267 | `BridgeConfig`, `SessionState`, `TransportType`, `MCPErrorCode` |
| `config.py` | 156 | Bridge configuration |
| `main.py` (bridge/) | 109 | Bridge entry point |
| `main.py` (src/) | 969 | FastMCP server entry point — initializes all modules, registers 30+ tools |
| `bridge_server.py` (src/) | 483 | Standalone bridge server variant |
| `mcp_server.py` (src/) | 187 | Minimal demo MCP server |

**MCP architecture:**

```
Web Browser / Tauri WebView
    │
    │ WebSocket / SSE
    │
    ▼
BridgeServer (FastAPI)
    │
    │ stdin/stdout JSON-RPC
    │
    ▼
MCPProcessManager
    │
    │ subprocess.Popen
    │
    ▼
FastMCP Server (src/main.py)
    │
    │ @mcp.tool() decorators
    │
    ▼
30+ registered tools:
  search_rules, search_documents, roll_dice,
  create_character, generate_npc, manage_campaign,
  manage_session, get_performance_stats, ...
```

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Protocol | MCP (JSON-RPC 2.0 over stdio) | Direct Rust function calls |
| Bridge | FastAPI WebSocket/SSE → MCP subprocess | No bridge needed (monolith) |
| Web access | Full web client via bridge | TUI only (ratatui) |
| Tool registration | `@mcp.tool()` decorator | Direct function calls |
| Process management | Subprocess lifecycle with health checks | Single process |

---

### 8. ttrpg-features/ (24 files, 14,694 lines)


TTRPG-specific features: campaign management, character generation, personality system, session management.

**Source:** `src/campaign/`, `src/character_generation/`, `src/personality/`, `src/session/`

#### Campaign (6 files, 2,554 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `campaign_manager.py` | 756 | `CampaignManager` — CRUD for campaigns with arc tracking |
| `campaign_manager_returns.py` | 423 | Extended campaign operations |
| `rulebook_linker.py` | 534 | `RulebookLinker` — link campaign events to rulebook passages |
| `mcp_tools.py` | 389 | MCP tool registration for campaign operations |
| `models.py` | 312 | Campaign data models |

#### Character Generation (10 files, 8,797 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `character_generator.py` | 1,234 | `CharacterGenerator` — D&D-style stat generation, racial bonuses, class goals |
| `enhanced_generator.py` | 1,456 | Extended generation with multi-genre support (Cyberpunk, Sci-Fi, Horror, Post-Apocalyptic, Superhero) |
| `npc_generator.py` | 1,123 | `NPCGenerator` — NPC creation with personality traits |
| `backstory_generator.py` | 923 | AI-powered backstory generation |
| `name_generator.py` | 756 | Cultural name generation |
| `equipment_generator.py` | 623 | Equipment and inventory generation |
| `validators.py` | 534 | Character validation rules |
| `mcp_tools.py` | 412 | MCP tool registration |
| `models.py` | 834 | Character models with genre-specific data (CyberpunkAugmentation, CosmicHorrorSanity, etc.) |

#### Personality (4 files, 1,806 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `personality_manager.py` | 623 | `PersonalityManager` — DM persona management |
| `personality_extractor.py` | 456 | Extract personality traits from conversation |
| `response_generator.py` | 534 | Personality-aware response generation |

#### Session (4 files, 1,537 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `session_manager.py` | 534 | `SessionManager` — session state, initiative, combat |
| `mcp_tools.py` | 445 | MCP tool registration for session operations |
| `models.py` | 389 | Session data models |

**BONES comparison:**

| Feature | MDMAI | TTTTRPS (BONES) |
|---------|-------|-----------------|
| Campaign management | Basic CRUD + arc tracking (2,554 lines) | `campaign/` + `campaign_manager.rs` (~5,000 lines) |
| Character generation | Multi-genre (Cyberpunk/Horror/SciFi), 8,797 lines | `character_gen/` (~2,000 lines) |
| NPC generation | Basic NPC + backstory (2,046 lines) | `npc_gen/` (~5,000 lines, with dialects/vocabulary) |
| Personality | 3-file system (1,806 lines) | `personality/` (~3,000 lines, with blending/templates) |
| Session management | Basic session + combat (1,537 lines) | `session/` + `session_manager.rs` (~6,200 lines, with conditions/timeline) |
| Rulebook linking | `rulebook_linker.py` (534 lines) | Not implemented |
| Multi-genre chars | 6 genres (fantasy/cyberpunk/horror/scifi/post-apoc/superhero) | Fantasy-focused |

---

### 9. document-processing/ (1 file, 512 lines)

Trimmed from 11 files / 4,965 lines — PDF extraction, chunking, embedding generation, ebook parsing, content enrichment, and the ingestion pipeline all already exist in BONES (`adapters/extractor_*.py`, `adapters/embedder_*.py`, `services/ingestion_pipeline.py`, `services/content_classifier.py`). Only the adaptive learning system is unique.

**Source:** `src/pdf_processing/adaptive_learning.py`

| File | Lines | Purpose |
|------|------:|---------|
| `adaptive_learning.py` | 512 | `PatternTemplate` + `AdaptiveLearner` — learns regex patterns and field positions from user feedback to improve future content extraction. Tracks per-pattern success rates, usage counts, and confidence scores |

---

### 10. source-management/ (7 files, 3,141 lines)

Source (rulebook/adventure/supplement) lifecycle management: validation, organization, and flavor text integration.

**Source:** `src/source_management/`

| File | Lines | Purpose |
|------|------:|---------|
| `source_manager.py` | 756 | `SourceManager` — source lifecycle (add, validate, organize, process) |
| `source_validator.py` | 534 | Source quality validation |
| `source_organizer.py` | 456 | Source categorization and metadata extraction |
| `flavor_integrator.py` | 389 | `FlavorIntegrator` — integrate flavor text from sources |
| `mcp_tools.py` | 445 | MCP tool registration |
| `models.py` | 356 | `Source`, `FlavorSource`, `SourceMetadata`, `SourceType` |

**BONES comparison:**

| Aspect | MDMAI | TTTTRPS (BONES) |
|--------|-------|-----------------|
| Source management | Full lifecycle (add/validate/organize) | Ingestion pipeline only |
| Quality validation | Source quality scoring | Not implemented |
| Flavor integration | Dedicated flavor text handling | Not implemented |
| Source types | Rulebook, Adventure, Supplement, Homebrew | Content types in chunks |

---

### 11. core-infrastructure/ (8 files, 3,654 lines)

Audit logging, structured logging, and general utilities. Trimmed from 17 files / 6,838 lines — ChromaDB wrapper, connection pooling, `Result<T,E>` pattern (Rust-native), and error recovery removed as redundant.

**Source:** `src/core/` + `src/utils/` (filtered)

| File | Lines | Purpose |
|------|------:|---------|
| `logging_system.py` | 389 | Structured logging with correlation IDs |
| `utils/audit_logger.py` | 312 | Audit logging utilities |
| `utils/serialization.py` | 234 | JSON/msgpack serialization helpers |
| `utils/user_interaction.py` | 312 | User interaction tools (MCP-based prompts) |
| `utils/performance_logger.py` | 189 | Performance logging |
| `utils/file_size_handler.py` | 156 | File size validation |
| `utils/error_messages.py` | 134 | Error message templates |
| `utils/exceptions.py` | 123 | Custom exception hierarchy |

---

## Cross-Feature Dependency Graph

```
main.py (MCP Server Entry)
  ├── ai_providers.enterprise_router
  │     ├── ai_providers.intelligent_router
  │     ├── ai_providers.fallback_manager
  │     ├── ai_providers.load_balancer
  │     ├── ai_providers.model_router
  │     ├── ai_providers.advanced_cost_optimizer
  │     ├── ai_providers.health_monitor
  │     └── ai_providers.sla_monitor
  │
  ├── security.security_manager
  │     ├── security.access_control
  │     ├── security.input_validator
  │     ├── security.rate_limiter
  │     └── security.security_audit
  │
  ├── context.context_manager
  │     ├── context.persistence (PostgreSQL)
  │     ├── context.synchronization (Redis)
  │     ├── context.translation
  │     └── context.versioning
  │
  ├── model_selection.intelligent_model_selector
  │     ├── model_selection.task_categorizer
  │     ├── model_selection.ab_testing
  │     ├── model_selection.preference_learner
  │     └── model_selection.context_aware_selector
  │
  ├── search.search_service
  │     ├── search.hybrid_search (ChromaDB + BM25)
  │     ├── search.query_processor
  │     └── search.query_completion
  │
  ├── performance.cache_manager
  │     ├── performance.cache_system
  │     └── performance.parallel_processor
  │
  ├── campaign.campaign_manager
  ├── character_generation.character_generator
  ├── personality.personality_manager
  ├── session.session_manager
  ├── source_management.source_manager
  └── pdf_processing.pipeline

bridge/ (FastAPI WebSocket/SSE)
  ├── bridge.bridge_server
  │     ├── bridge.mcp_process_manager  → subprocess(main.py)
  │     ├── bridge.session_manager
  │     └── bridge.protocol_translator
```

## BONES Gap Analysis Summary

### Features MDMAI Has That BONES Lacks

| Priority | Feature | MDMAI Scale | BONES Status | Gap Severity |
|----------|---------|-------------|--------------|-------------|
| **MEDIUM** | Circuit breaker + fallback routing | 4,786 LOC | Basic router (~1,500 LOC) | **Medium** |
| **HIGH** | Model selection (A/B testing, preference learning, task categorization) | 7,432 LOC | Basic selector | **Large** |
| **LOW** | Input validation + rate limiting + audit logging | 1,873 LOC | Basic (~800 LOC) | **Small** |
| **MEDIUM** | Context management (versioning, sync, translation) | 10,119 LOC | Implicit state | **Large** |
| **MEDIUM** | MCP protocol support | 3,862 LOC | Direct function calls | **Architectural** |
| **LOW** | Performance system (caching, parallel processing) | 5,383 LOC | Tokio async | **Small** |
| **LOW** | Query completion/clarification | 845 LOC | Not implemented | **Small** |
| **LOW** | Source management lifecycle | 3,141 LOC | Ingestion only | **Small** |
| **LOW** | Multi-genre character generation | 8,797 LOC | Fantasy-focused (~2K LOC) | **Medium** |

### Features BONES Has That MDMAI Lacks

| Feature | BONES Scale | MDMAI Status |
|---------|-------------|--------------|
| NPC dialect transformation | ~5,000 LOC | Not implemented |
| Vocabulary banks + cultural naming | ~2,800 LOC | Basic name generator |
| TTRPG content classification (20 systems) | ~5,500 LOC | Not implemented |
| Query preprocessing (SymSpell + synonyms) | ~2,500 LOC | Basic query processing |
| Combat tracker (conditions, initiative, HP) | ~3,000 LOC | Basic combat (534 LOC) |
| Session timeline (30+ event types) | ~1,500 LOC | Not implemented |
| Archetype registry | Not present | Not implemented |
| Personality blending (weighted interpolation) | ~3,000 LOC | Simple personality (1,806 LOC) |
| SurrealDB unified storage (graph + vector + FTS) | ~7,000 LOC | ChromaDB (vectors only) + JSON |
| Embedded search engine (no external process) | Native | ChromaDB process required |

### Architectural Differences

| Dimension | MDMAI | TTTTRPS (BONES) |
|-----------|-------|-----------------|
| **Language** | Python (server) + TypeScript (frontend) + Rust (desktop shell) | Rust (everything) |
| **Architecture** | MCP server + FastAPI bridge + GUI clients | Monolithic TUI |
| **Database** | ChromaDB (vectors) + PostgreSQL (context) + Redis (sync) + JSON (usage) | SurrealDB (everything) |
| **AI access** | Multi-provider with enterprise routing | Multi-provider with basic routing |
| **Deployment** | Server process + GUI clients | Single binary |
| **Strength** | Provider routing patterns, context management | TTRPG domain depth, performance, simplicity |

## File Count Summary

| Subdir | Files | Lines | Layer |
|--------|------:|------:|-------|
| `ai-provider-infrastructure/` | 11 | 4,786 | Circuit breaker routing, fallback, 3 provider impls, unified streaming |
| `enterprise-security/` | 3 | 1,873 | Input validation, rate limiting, audit logging |
| `context-management/` | 14 | 10,119 | Context persistence + sync + versioning |
| `model-selection/` | 11 | 7,432 | Intelligent model selection + A/B testing |
| `performance-system/` | 11 | 5,383 | Caching + parallel processing |
| `search-system/` | 10 | 5,225 | Hybrid search + query processing |
| `mcp-bridge/` | 12 | 3,862 | MCP subprocess + WebSocket/SSE bridge |
| `ttrpg-features/` | 24 | 14,694 | Campaign + character + personality + session |
| `document-processing/` | 1 | 512 | Adaptive learning for extraction (only file not already in BONES) |
| `source-management/` | 7 | 3,141 | Source lifecycle management |
| `core-infrastructure/` | 8 | 3,654 | Audit logging, structured logging, general utilities |
| **Total** | **109** | **60,681** | |
