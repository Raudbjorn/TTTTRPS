# Copilot as an Embedding Provider

Import closure for GitHub Copilot's dual role as both LLM and embedding provider. Traces the full path from `LLMProvider::embeddings()` through the Copilot OAuth client to the `/embeddings` API endpoint, including the Device Code authentication flow and shared token storage infrastructure.

**31 files, 10,364 lines** across 4 subdirectories.

## Architecture

```
                          ┌──────────────────────────────────┐
                          │  Consumer (search, ingestion)    │
                          │  calls provider.embeddings(text) │
                          └──────────────┬───────────────────┘
                                         │
              ┌──────────────────────────┐│┌──────────────────────────────┐
              │  EmbeddingProvider trait  │││  LLMProvider trait           │
              │  (embedding-infra/)      │││  (provider/)                 │
              │                          │││                              │
              │  Ollama, OpenAI impls    │││  .embeddings() default: Err  │
              │  via create_provider()   │││  .supports_embeddings()      │
              └──────────────────────────┘│└──────────────┬───────────────┘
                                          │               │
              TWO INDEPENDENT PATHS       │               │
              for generating embeddings   │               │
                                          │  ┌────────────┴──────────────┐
                                          │  │  CopilotLLMProvider       │
                                          │  │  (provider/copilot.rs)    │
                                          │  │                           │
                                          │  │  supports_embeddings: true│
                                          │  │  overrides .embeddings()  │
                                          │  └────────────┬──────────────┘
                                          │               │
                                          │  ┌────────────┴──────────────┐
                                          │  │  CopilotClient            │
                                          │  │  (copilot-api/client.rs)  │
                                          │  │                           │
                                          │  │  .embeddings() builder    │
                                          │  └────────────┬──────────────┘
                                          │               │
                                ┌─────────┴───────────────┴────────────┐
                                │  Device Code OAuth                   │
                                │  (copilot-api/auth/)                 │
                                │                                      │
                                │  GitHub token → Copilot API token    │
                                │  Auto-refresh (~30 min lifetime)     │
                                └─────────────┬────────────────────────┘
                                              │
                                ┌─────────────┴────────────────────────┐
                                │  Token Storage                       │
                                │  (oauth-storage/)                    │
                                │                                      │
                                │  File / Keyring / Memory backends    │
                                │  Shared with Claude + Gemini OAuth   │
                                └──────────────────────────────────────┘
```

**Key insight:** The codebase has two independent embedding paths:

1. **`EmbeddingProvider` trait** (`embedding-infra/`) — standalone embedding providers (Ollama, OpenAI) created via `create_provider()` factory. These are purpose-built for embeddings only.

2. **`LLMProvider::embeddings()`** (`provider/`) — optional method on the LLM trait. Most providers return `Err(EmbeddingNotSupported)`. Copilot is the **only** provider that overrides this to return `true` from `supports_embeddings()` and implements the actual embedding call.

There is no bridge between the two paths. A consumer that needs embeddings either uses `EmbeddingProvider` (Ollama/OpenAI) **or** calls `LLMProvider::embeddings()` on a Copilot instance.

## Embedding Request Flow

```
1. CopilotLLMProvider::embeddings(text)
   ├── Check is_authenticated() → Err(AuthError) if not
   ├── Delegate to CopilotClient::embeddings(&text)
   │
2. CopilotClient → EmbeddingsRequestBuilder
   ├── Model: "text-embedding-3-small" (default)
   ├── Input: Single(text) or Multiple(texts)
   ├── Optional: dimensions, encoding_format
   │
3. EmbeddingsRequestBuilder::send()
   ├── Serialize EmbeddingRequest → JSON
   ├── POST /embeddings (via authenticated HTTP client)
   ├── ensure_valid_copilot_token() (auto-refresh if expired)
   │
4. Deserialize EmbeddingResponse
   ├── response.first_embedding() → Option<&[f32]>
   └── Return Vec<f32> (1536 dimensions for text-embedding-3-small)
```

## Subdirectories

### 1. provider/ (6 files, 3,203 lines)

The LLM provider layer — trait definition, Copilot adapter, factory, cost tracking.

| File | Lines | Source | Purpose |
|------|------:|--------|---------|
| `llm_provider_trait.rs` | 54 | `core/llm/router/provider.rs` | `trait LLMProvider` — `embeddings()`, `supports_embeddings()`, `chat()`, `stream_chat()` |
| `copilot.rs` | 1,216 | `core/llm/providers/copilot.rs` | `CopilotLLMProvider` — wraps `CopilotClient`, type-erased storage via `CopilotClientTrait`, implements `embeddings()` by calling `client.embeddings(&text).first_embedding()` |
| `providers_mod.rs` | 912 | `core/llm/providers/mod.rs` | `ProviderConfig::Copilot` factory, `PROVIDERS` metadata table, `AuthMethod::DeviceCode` |
| `cost.rs` | 793 | `core/llm/cost.rs` | `ProviderPricing`, `TokenUsage`, `CostTracker` — used by Copilot for usage reporting |
| `llm_types.rs` | 176 | `core/llm/router/types.rs` | `ChatRequest`, `ChatResponse`, `ChatChunk` — shared types (Copilot also uses these for chat, not just embeddings) |
| `llm_error.rs` | 52 | `core/llm/router/error.rs` | `LLMError` enum — `EmbeddingNotSupported`, `AuthError`, `ApiError`, `RateLimited` |

**The embedding-specific code in `copilot.rs`** (lines 1006–1060):
- `supports_embeddings() -> true` — Copilot is the only provider returning true
- `embeddings(text) -> Result<Vec<f32>>` — checks auth, calls `client.embeddings()`, maps errors (`needs_auth()` → `AuthError`, `RateLimited` → `RateLimited`, others → `ApiError`), extracts `first_embedding()`

---

### 2. copilot-api/ (15 files, 3,364 lines)

Self-contained Copilot gate module — client, embedding API builder, auth, models.

| File | Lines | Source | Purpose |
|------|------:|--------|---------|
| **Client** | | | |
| `client.rs` | 552 | `oauth/copilot/client.rs` | `CopilotClient<S: CopilotTokenStorage>` — `.embeddings()` returns `EmbeddingsRequestBuilder`, also: `start_device_flow()`, `poll_for_token()`, `complete_auth()`, `sign_out()` |
| `config.rs` | 165 | `oauth/copilot/config.rs` | `CopilotConfig` — API base URL, timeouts, VS Code version headers |
| `error.rs` | 166 | `oauth/copilot/error.rs` | `Error` enum: Config, Storage, Auth, Api, RateLimited, InvalidResponse. `.needs_auth()` method |
| `mod.rs` | 157 | `oauth/copilot/mod.rs` | Re-exports: `CopilotClient`, `CopilotConfig`, `DeviceFlowPending`, `PollResult`, `EmbeddingResponse` |
| **API builders** | | | |
| `api/embeddings.rs` | 267 | `oauth/copilot/api/embeddings.rs` | `EmbeddingsRequestBuilder` — fluent builder: `.model()`, `.input()`, `.inputs()`, `.dimensions()`, `.send()`. Default model: `text-embedding-3-small`. POST to `/embeddings` |
| `api/mod.rs` | 19 | `oauth/copilot/api/mod.rs` | Module re-exports |
| **Auth (Device Code flow)** | | | |
| `auth/device_flow.rs` | 359 | `oauth/copilot/auth/device_flow.rs` | `start_device_flow()` → `DeviceFlowPending { verification_uri, user_code }`. `poll_for_token()` → `PollResult::Pending \| Complete(github_token)` |
| `auth/token_exchange.rs` | 235 | `oauth/copilot/auth/token_exchange.rs` | `exchange_for_copilot_token(github_token)` → `(copilot_token, expires_at)`. GitHub OAuth token → short-lived Copilot API token |
| `auth/refresh.rs` | 285 | `oauth/copilot/auth/refresh.rs` | `ensure_valid_copilot_token()` — proactive refresh with 60-second buffer |
| `auth/constants.rs` | 118 | `oauth/copilot/auth/constants.rs` | Endpoint URLs, `CLIENT_ID`, `API_VERSION`, `EDITOR_PLUGIN_VERSION` |
| `auth/mod.rs` | 56 | `oauth/copilot/auth/mod.rs` | Auth module re-exports |
| **Models** | | | |
| `models/embeddings.rs` | 229 | `oauth/copilot/models/embeddings.rs` | `EmbeddingRequest`, `EmbeddingInput` (Single/Multiple), `EncodingFormat` (Float/Base64), `EmbeddingResponse` with `.first_embedding()`, `EmbeddingData`, `EmbeddingUsage` |
| `models/auth.rs` | 437 | `oauth/copilot/models/auth.rs` | `DeviceCodeResponse`, `GitHubTokenResponse`, `CopilotTokenResponse`, `TokenInfo`, `TokenExchangeConfig` |
| `models/mod.rs` | 29 | `oauth/copilot/models/mod.rs` | Model re-exports |
| **Storage** | | | |
| `storage/storage.rs` | 290 | `oauth/copilot/storage.rs` | `trait CopilotTokenStorage` (load/save/remove), `GateStorageAdapter<S: GateStorage>` (adapts shared OAuth storage), `MemoryTokenStorage` |

**Two-step token lifecycle:**
```
GitHub Device Code flow
  └── user_code + verification_uri → user authenticates in browser
       └── poll_for_token() → github_token (long-lived gho_xxx)
            └── exchange_for_copilot_token() → copilot_token (~30 min)
                 └── ensure_valid_copilot_token() → auto-refresh before expiry
```

---

### 3. embedding-infra/ (4 files, 844 lines)

The alternative embedding path — standalone `EmbeddingProvider` trait and its implementations.

| File | Lines | Source | Purpose |
|------|------:|--------|---------|
| `embeddings.rs` | 366 | `core/search/embeddings.rs` | `trait EmbeddingProvider` — `embed()`, `embed_batch()`, `dimensions()`. `EmbeddingCache` (LRU with TTL). `CachedEmbeddingProvider` wrapper |
| `providers_mod.rs` | 44 | `core/search/providers/mod.rs` | `create_provider(config)` factory — maps "ollama"/"openai" strings to concrete providers |
| `ollama.rs` | 180 | `core/search/providers/ollama.rs` | `OllamaEmbeddingProvider` — calls Ollama `/api/embed` endpoint |
| `openai.rs` | 254 | `core/search/providers/openai.rs` | `OpenAIEmbeddingProvider` — calls OpenAI `/v1/embeddings` endpoint |

**Included for context**, not because Copilot uses this path. Shows the two parallel embedding architectures:

| Aspect | `EmbeddingProvider` | `LLMProvider::embeddings()` |
|--------|--------------------|-----------------------------|
| Trait | `EmbeddingProvider` (search module) | `LLMProvider` (llm module) |
| Providers | Ollama, OpenAI | **Copilot only** |
| Factory | `create_provider(config)` | `ProviderConfig::create_provider()` |
| Cache | Built-in `CachedEmbeddingProvider` | None (caller must cache) |
| Batch | `embed_batch()` native | Single-text only |
| Auth | API key | OAuth Device Code |
| Dimensions | Configured per-provider | 1536 (text-embedding-3-small default) |

---

### 4. oauth-storage/ (6 files, 2,953 lines)

Shared OAuth token persistence — used by Copilot, Claude, and Gemini providers.

| File | Lines | Source | Purpose |
|------|------:|--------|---------|
| `mod.rs` | 265 | `oauth/storage/mod.rs` | `trait TokenStorage` (shared across all OAuth providers), `StorageType` enum |
| `file.rs` | 660 | `oauth/storage/file.rs` | `FileTokenStorage` — JSON file at `~/.config/ttrpg-assistant/<provider>-auth.json` |
| `keyring.rs` | 479 | `oauth/storage/keyring.rs` | `KeyringTokenStorage` — system keyring (GNOME Keyring, macOS Keychain) |
| `memory.rs` | 400 | `oauth/storage/memory.rs` | `MemoryTokenStorage` — in-memory for testing |
| `token.rs` | 632 | `oauth/token.rs` | `TokenInfo` — access_token, refresh_token, expiry, scope. Shared format across providers |
| `oauth_error.rs` | 517 | `oauth/error.rs` | `AuthError` enum — storage, flow, and transport errors |

**Copilot's storage adapter** (`copilot-api/storage/storage.rs:GateStorageAdapter`) wraps these shared backends to present the `CopilotTokenStorage` trait, which adds Copilot-specific token fields (github_token, copilot_token, expires_at).

---

## What's NOT Included

- **Chat API builders** (`api/chat.rs`, `api/models.rs`, `api/usage.rs`) — chat path, not embeddings
- **Chat models** (`models/chat.rs`, `models/streaming.rs`, `models/models.rs`) — chat serialization types
- **Transform layer** (`transform/openai.rs`, `transform/anthropic.rs`) — bidirectional format conversion for chat, no embedding involvement
- **TUI views** (`tui/views/settings.rs`) — Device Code modal UI. Relevant to auth flow but not to the embedding architecture itself
- **Config** (`config.rs`) — `EmbeddingConfig` configures the Ollama/OpenAI path, not Copilot

## File Count Summary

| Subdir | Files | Lines | Role |
|--------|------:|------:|------|
| `provider/` | 6 | 3,203 | LLM trait + Copilot adapter + factory |
| `copilot-api/` | 15 | 3,364 | Copilot client, embedding API, auth, models |
| `embedding-infra/` | 4 | 844 | Alternative embedding path (context) |
| `oauth-storage/` | 6 | 2,953 | Shared token persistence |
| **Total** | **31** | **10,364** | |
