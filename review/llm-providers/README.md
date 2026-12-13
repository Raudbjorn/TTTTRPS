# LLM Providers

## What It Does

This extraction covers the full LLM client stack: the abstract provider protocol, the routing/registry layer, all 13 concrete provider implementations, and the OAuth/credential infrastructure that authenticates them. In BONES terms, this combines four architecture components into one cohesive unit:

| BONES Component | TTTTRPS Implementation |
|---|---|
| **LLMClient** protocol | `LLMProvider` trait (`router/provider.rs`) |
| **ProviderRegistry** | `LLMRouter` (`router/mod.rs`) |
| **AnthropicLLMClient** + all providers | 13 implementations in `providers/` |
| **TokenStore** (OAuth) | `oauth/` tree + `CredentialManager` via system keyring |

## Key Types

### LLMProvider Trait (the Protocol)

```
File: src/core/llm/router/provider.rs
```

| Method | Purpose |
|--------|---------|
| `id()` / `name()` / `model()` | Provider identity |
| `chat(ChatRequest) -> Result<ChatResponse>` | Synchronous completion |
| `stream_chat(ChatRequest) -> Result<Receiver<ChatChunk>>` | Streaming completion |
| `embeddings(text) -> Result<Vec<f32>>` | Embedding generation |
| `health_check() -> bool` | Liveness probe |
| `pricing() -> Option<ProviderPricing>` | Cost metadata |
| `supports_streaming()` / `supports_embeddings()` | Capability flags |

### LLMRouter (the Registry)

```
File: src/core/llm/router/mod.rs
```

| Capability | Detail |
|------------|--------|
| Provider storage | `HashMap<String, Arc<dyn LLMProvider>>` |
| Registration | `add_provider()` / `remove_provider()` |
| Routing strategies | `Priority`, `CostOptimized`, `LatencyOptimized`, `RoundRobin`, `Random` |
| Health tracking | Circuit breaker pattern (Closed/Open/HalfOpen) via `HealthTracker` |
| Cost tracking | Per-provider token counting, monthly/daily budgets via `CostTracker` |
| Automatic fallback | Tries next provider on failure (configurable) |
| Stream management | Active stream tracking with cancellation support |
| Budget enforcement | Rejects requests when budget exceeded |

### Router Supporting Types

| Type | File | Purpose |
|------|------|---------|
| `ChatRequest` / `ChatResponse` | `router/types.rs` | Request/response models |
| `ChatChunk` / `ChatMessage` | `router/types.rs` | Streaming and message types |
| `LLMError` | `router/error.rs` | Error enum (ApiError, Timeout, BudgetExceeded, etc.) |
| `RouterConfig` / `RoutingStrategy` | `router/config.rs` | Router configuration |
| `ProviderStats` | `router/stats.rs` | Per-provider success/failure/latency/cost stats |
| `LLMRouterBuilder` | `router/builder.rs` | Builder pattern for router construction |
| `HealthTracker` / `CircuitState` | `health.rs` | Circuit breaker state machine |
| `CostTracker` / `TokenUsage` / `ProviderPricing` | `cost.rs` | Token counting and cost calculation |

### Provider Implementations (13 Providers)

| Provider | File | Auth Method | Notes |
|----------|------|-------------|-------|
| **Ollama** | `providers/ollama.rs` | Host URL | Local inference, no API key |
| **OpenAI** | `providers/openai.rs` | API key | GPT-4o, embeddings; also used as base for OpenAI-compatible APIs |
| **Claude (OAuth)** | `providers/claude.rs` | OAuth PKCE | Uses `oauth/claude/` for token management |
| **Google AI** | `providers/google.rs` | API key | Gemini via Google AI Studio |
| **Gemini (OAuth)** | `providers/gemini.rs` | OAuth PKCE | Uses `oauth/gemini/` for Cloud Code auth |
| **Copilot** | `providers/copilot.rs` | Device Code | GitHub Copilot via `oauth/copilot/` |
| **OpenRouter** | `providers/openrouter.rs` | API key | OpenAI-compatible wrapper |
| **Mistral** | `providers/mistral.rs` | API key | OpenAI-compatible wrapper |
| **Groq** | `providers/groq.rs` | API key | OpenAI-compatible wrapper |
| **Together** | `providers/together.rs` | API key | OpenAI-compatible wrapper |
| **Cohere** | `providers/cohere.rs` | API key | Native Cohere API |
| **DeepSeek** | `providers/deepseek.rs` | API key | OpenAI-compatible wrapper |
| **Meilisearch** | `providers/search.rs` | Host + key | Proxies to Meilisearch chat completions |

### ProviderConfig (Factory + Persistence)

```
File: src/core/llm/providers/mod.rs
```

`ProviderConfig` is a `#[derive(Serialize, Deserialize)]` enum with one variant per provider. Key methods:

- `create_provider() -> Arc<dyn LLMProvider>` -- Factory: config -> live provider
- `provider_id()` -- Canonical string ID
- `requires_proxy()` -- Whether the provider needs the OpenAI-compatible proxy
- `from_parts(id, api_key, host, model)` -- Build from UI/config inputs
- `with_api_key()` / `without_secret()` -- Inject/strip credentials for persistence
- `auth_method()` -- Derive auth type from variant

`PROVIDERS` is a static metadata table of all known providers (`ProviderMeta` structs with display name, auth method, default model, placeholder text).

### LLMManager (High-Level Orchestrator)

```
File: src/core/llm/mod.rs
```

Wraps `LLMRouter` + `LLMProxyService` + `MeilisearchChatClient`:

- Manages the OpenAI-compatible HTTP proxy for providers that need translation
- Handles provider switching (unregister old, register new)
- Configures Meilisearch chat workspaces
- Provides `chat()` and `chat_stream()` convenience methods

### OAuth Infrastructure

Three OAuth implementations for free-tier providers:

| Module | Auth Flow | Providers |
|--------|-----------|-----------|
| `oauth/claude/` | OAuth 2.0 PKCE | Claude (Anthropic) |
| `oauth/gemini/` | OAuth 2.0 PKCE | Gemini (Google Cloud) |
| `oauth/copilot/` | Device Code Flow | GitHub Copilot |

Shared infrastructure:

| Module | Purpose |
|--------|---------|
| `oauth/storage/` | `TokenStorage` trait + FileTokenStorage, MemoryTokenStorage, KeyringTokenStorage, CallbackStorage |
| `oauth/auth/` | Generic OAuth flow framework (config, PKCE, state machine) |
| `oauth/providers/` | Provider-specific OAuth registration and token exchange |
| `oauth/token.rs` | `TokenInfo` struct (access token, refresh token, expiry) |
| `oauth/error.rs` | Auth error types |
| `oauth/callback_server.rs` | Local HTTP server for OAuth redirect callbacks |

### Configuration

```
File: src/config.rs
```

`AppConfig` loads from `~/.config/ttttrps/config.toml`. The `LlmConfig` field holds `HashMap<String, ProviderConfig>` -- each configured provider stored as a TOML table. API keys are NOT in the config file; they live in the system keyring via `CredentialManager` and are injected at startup via `with_api_key()`.

## How It Operates

### Provider Registration (Startup)

```
AppConfig::load()
  -> config.llm.providers (HashMap<String, ProviderConfig>)
  -> for each provider:
       1. CredentialManager.get(provider_id) -> Option<api_key>
       2. provider_config.with_api_key(key)  -> ProviderConfig with secret
       3. provider_config.create_provider()  -> Arc<dyn LLMProvider>
       4. router.add_provider(provider)      -> registered + health init + pricing set
```

### Request Routing

```
router.chat(ChatRequest)
  1. Check budget (reject if over monthly/daily limit)
  2. If request.provider is set, try that first
  3. Otherwise, order providers by routing strategy:
     - Priority: config order
     - CostOptimized: lowest average cost first
     - LatencyOptimized: lowest average latency first
     - RoundRobin: rotate through available
     - Random: shuffle
  4. For each provider:
     a. Check circuit breaker (skip if Open)
     b. Execute with timeout
     c. On success: record latency + usage + cost, return response
     d. On failure: record failure, trip circuit if threshold hit, try next
  5. If all fail: return last error or NoProvidersAvailable
```

### OAuth Flow (Claude/Gemini)

```
1. User triggers "Add Claude" in TUI settings
2. Provider creates OAuthFlow with PKCE challenge
3. Authorization URL displayed to user -> opens browser
4. User authenticates with Anthropic/Google
5. Callback server receives authorization code
6. Code exchanged for access + refresh tokens
7. Tokens stored via TokenStorage (file or keyring)
8. Subsequent requests: auto-refresh expired tokens
```

### Streaming

```
router.stream_chat(ChatRequest)
  1. Budget check
  2. Select provider via routing strategy
  3. Check supports_streaming()
  4. Create StreamState tracking entry
  5. Spawn tokio task:
     a. Call provider.stream_chat() -> mpsc::Receiver<ChatChunk>
     b. Forward chunks, tracking cancel state
     c. On completion: record success metrics
     d. Cleanup StreamState
  6. Return receiver to caller
```

## Integration Points

- **TUI Chat View** (`tui/views/chat.rs`): Calls `router.chat()` or `router.stream_chat()` for DM assistant conversations
- **Meilisearch Chat** (`core/search_chat/`): `LLMManager` bridges LLM providers to Meilisearch's chat completions API via an OpenAI-compatible proxy
- **NPC Generation** (`core/campaign/generation/`): Uses the router for LLM-powered NPC/campaign/session generation
- **Claude Document Extractor** (`ingestion/claude_extractor.rs`): Uses `oauth/claude/ClaudeClient` directly (bypasses router) for document extraction
- **Config Persistence** (`config.rs`): Serializes `ProviderConfig` (without secrets) to TOML; credentials stored separately in keyring
- **Cost/Budget UI** (`tui/views/audit.rs`): Reads `CostTracker` stats for display
- **Health UI** (`tui/views/settings.rs`): Shows circuit breaker states and provider health

## BONES Mapping

| BONES | TTTTRPS | Difference |
|-------|---------|------------|
| `LLMClient.complete()` | `LLMProvider.chat()` | Same concept; TTTTRPS also has `stream_chat()` |
| `ProviderRegistry.create_client()` | `ProviderConfig.create_provider()` | BONES auto-scans `llm_*.py`; TTTTRPS uses config-driven `HashMap` registration |
| `ProviderRegistry.list_providers()` | `LLMRouter.provider_ids()` | Equivalent |
| `ProviderRegistry.config_schema()` | `ProviderMeta` + `ProviderConfig` enum | TTTTRPS uses static metadata table + enum variants instead of runtime schema |
| `ProviderRegistry.get_auth_url()` | `OAuthFlow.start()` -> authorization URL | Equivalent for OAuth providers |
| `ProviderRegistry.handle_callback()` | `oauth/callback_server.rs` | TTTTRPS runs a local HTTP server for the redirect |
| `TokenStore` | `oauth/storage/` (`FileTokenStorage`, `KeyringTokenStorage`) | TTTTRPS has 4 storage backends; BONES defines one |
| Auth paths (API Key vs OAuth) | `AuthMethod` enum + `ProviderConfig` variants | TTTTRPS adds `DeviceCode` (Copilot) beyond BONES's API Key + OAuth |

### Beyond BONES

Features TTTTRPS has that BONES doesn't define:

- **Circuit breaker health tracking** with configurable failure thresholds
- **5 routing strategies** (BONES has no routing concept -- single provider)
- **Cost tracking + budget enforcement** with monthly/daily limits
- **Streaming with cancellation** support
- **OpenAI-compatible proxy** for providers that don't natively speak the OpenAI API
- **Provider statistics** (latency, success rate, cost per request)
- **3 OAuth implementations** (Claude PKCE, Gemini PKCE, Copilot Device Code)
- **Model selector** for intelligent model selection based on task complexity and subscription plan
