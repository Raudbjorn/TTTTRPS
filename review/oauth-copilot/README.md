# Copilot OAuth Provider

Complete import closure for authenticating against GitHub via OAuth 2.0 Device Code flow (RFC 8628) and enabling the Copilot provider in the LLM router. This provider is unique: it serves as **both an LLM provider** (chat completions, streaming) **and an embedding provider** (text-embedding-3-small/large) through a single authentication.

## End-to-End Flow

```
User opens Settings -> Add Provider -> selects "Copilot (OAuth)"
    |
    v
[1] save_oauth_provider()                          <- tui-integration/
    Persists ProviderConfig::Copilot to config.toml
    |
    v
[2] start_device_code_flow()                       <- tui-integration/
    |-- CopilotLLMProvider::from_storage_name("auto")  <- provider/
    |-- copilot.start_device_flow()                <- provider/ -> oauth-flow/
    |     |-- POST github.com/login/device/code
    |     |   (form: client_id=Iv1.b507a08c87ecfe98, scope=read:user)
    |     |-- Returns DeviceFlowPending{device_code, user_code, verification_uri}
    |     \-- e.g. user_code="ABCD-1234", verification_uri=github.com/login/device
    |-- open::that(verification_url_with_code)       (opens browser)
    |-- Sends DeviceFlowUpdateKind::Started -> TUI  (shows user_code)
    |
    v
[3] User visits github.com/login/device
    -> Enters the displayed code (e.g. "ABCD-1234")
    -> Authorizes the VS Code Copilot application
    |
    v
[4] Background poll loop                           <- tui-integration/settings.rs
    |-- loop:
    |     |-- tokio::time::sleep(interval)
    |     |-- copilot.poll_for_token(&pending)     <- oauth-flow/auth/device_flow.rs
    |     |     |-- POST github.com/login/oauth/access_token
    |     |     |   (form: client_id, device_code, grant_type=device_code)
    |     |     |-- Response variants:
    |     |     |     Pending  -> continue polling
    |     |     |     SlowDown -> increase interval, continue
    |     |     |     Complete -> returns github_token (gho_xxx)
    |     |     |     Error    -> classify_copilot_error() -> user-friendly msg
    |     |
    |     v (on Complete)
    |-- Sends DeviceFlowUpdateKind::Completing -> TUI
    |
    v
[5] copilot.complete_auth(github_token)            <- oauth-flow/
    |-- exchange_for_copilot_token(github_token)   <- oauth-flow/auth/token_exchange.rs
    |     |-- GET api.github.com/copilot_internal/v2/token
    |     |   Headers: Authorization: token gho_xxx
    |     |            User-Agent: GitHubCopilotChat/0.26.7
    |     |            editor-version: vscode/1.96.2
    |     |            editor-plugin-version: copilot-chat/0.26.7
    |     |-- Returns CopilotTokenResponse{token, expires_at, refresh_in}
    |     \-- Copilot token is short-lived (~30 min)
    |-- storage.save(TokenInfo{github_token, copilot_token, copilot_expires_at})
    |-- llm.remove_provider("copilot")             (remove stale)
    |-- ProviderConfig::Copilot.create_provider()  <- provider/
    |-- llm.add_provider(fresh)                    (register with router)
    |-- Sends DeviceFlowUpdateKind::Complete -> TUI
    |
    v
[6] Provider is live -- router.chat()/stream_chat()/embeddings() use it
    |-- CopilotClient builds OpenAI-compatible API requests
    |     |-- chat().user("...").send()            <- api/chat.rs
    |     |-- chat().user("...").send_stream()     (SSE streaming)
    |     |-- embeddings().input("...").send()     <- api/embeddings.rs
    |-- On Copilot token expiry: automatic refresh via exchange_for_copilot_token()
    |     (re-exchanges long-lived GitHub token for new short-lived Copilot token)
    |-- Format conversion available:
          |-- OpenAI  <-> Copilot  (transform/openai.rs)
          |-- Anthropic <-> Copilot (transform/anthropic.rs)
```

## Subdirectories

### provider/ (7 files)

The `CopilotLLMProvider` adapter -- bridges the Copilot client into the `LLMProvider` trait. Unique among providers: `supports_embeddings()` returns true.

| File | Purpose |
|------|---------|
| `providers/copilot.rs` | `CopilotLLMProvider` (1216 lines) -- `LLMProvider` impl, `CopilotClientTrait`-style abstraction over storage backends, Device Code flow methods, chat + streaming + embeddings, cost tracking |
| `providers/mod.rs` | `ProviderConfig` enum (913 lines) -- `Copilot` variant with `storage_backend`/`model`/`max_tokens`, `create_provider()` factory, `PROVIDERS` metadata table |
| `router/provider.rs` | `LLMProvider` trait -- the interface `CopilotLLMProvider` implements |
| `router/types.rs` | `ChatRequest`, `ChatResponse`, `ChatChunk`, `MessageRole` |
| `router/error.rs` | `LLMError` -- includes `AuthError` variant |
| `cost.rs` | `ProviderPricing`, `TokenUsage` -- cost tracking per model |
| `health.rs` | `HealthTracker`, `CircuitState` -- health check (Copilot: `is_authenticated()`) |

**Dual capability -- LLM + Embeddings:**

```rust
// In CopilotLLMProvider (copilot.rs):
fn supports_embeddings(&self) -> bool { true }  // line ~1006

async fn embeddings(&self, input: &[String]) -> Result<Vec<Vec<f32>>> {
    // Uses client.embeddings().inputs(input).send()
    // Default model: text-embedding-3-small
}
```

This is distinct from other embedding-capable providers (Ollama, OpenAI) which use a separate `EmbeddingProvider` trait. Copilot embeds this capability directly in `LLMProvider`.

### oauth-flow/ (24 files)

Self-contained Copilot OAuth client -- the complete API layer for GitHub's Device Code flow and the Copilot API. Handles two-step authentication (GitHub OAuth -> Copilot token exchange), chat completions, embeddings, and bidirectional format conversion.

| Layer | Files | Purpose |
|-------|------:|---------|
| Top-level | 4 | `mod.rs` (module root + comprehensive re-exports), `client.rs` (`CopilotClient<S>` -- builder pattern, auth, chat/embeddings/models builders, automatic token refresh), `config.rs` (`CopilotConfig`), `error.rs` (error types including `DeviceCodeExpired`, `AuthorizationDenied`, `RefreshFailed`) |
| `auth/` | 4 | `device_flow.rs` (Device Code flow: `start_device_flow()`, `poll_for_token()`, `poll_until_complete()`, `DeviceFlowPending`, `PollResult`), `token_exchange.rs` (GitHub token -> Copilot token exchange), `refresh.rs` (proactive token refresh with 60-second buffer), `constants.rs` (client IDs, URLs, API version, polling limits) |
| `api/` | 4 | `chat.rs` (`ChatRequestBuilder` -- model, messages, temperature, streaming), `embeddings.rs` (`EmbeddingsRequestBuilder` -- model, input, dimensions, encoding format), `models.rs` (model listing), `usage.rs` (quota/usage tracking) |
| `models/` | 5+1 | `auth.rs` (`DeviceCodeResponse`, `GitHubTokenResponse`, `CopilotTokenResponse`, `TokenInfo`), `chat.rs` (`ChatRequest`, `ChatResponse`, `Message`, `Role`, `Content`, `ContentPart`, `ImageUrl`), `embeddings.rs` (`EmbeddingRequest`, `EmbeddingResponse`, `EmbeddingInput`, `EncodingFormat`), `models.rs` (`ModelInfo`, `ModelsResponse`, `ModelCapabilities`), `streaming.rs` (`StreamChunk`, `StreamData`, `SseParser`), `mod.rs` |
| `storage.rs` | 1 | `CopilotTokenStorage` trait, `GateStorageAdapter` (wraps shared `TokenStorage` -- maps github_token/copilot_token to gate's access_token/refresh_token convention), `MemoryTokenStorage` |
| `transform/` | 2+1 | `openai.rs` (OpenAI <-> Copilot format conversion), `anthropic.rs` (Anthropic <-> Copilot format conversion with stream state tracking), `mod.rs` |

**Two-step authentication handled here:**
1. **GitHub OAuth** -- Device Code flow gets a long-lived GitHub token (gho_xxx)
2. **Copilot token exchange** -- GitHub token exchanged for short-lived Copilot API token (~30 min)
3. **Automatic refresh** -- On each API call, checks if Copilot token is within 60-second buffer of expiry; if so, re-exchanges the GitHub token for a fresh Copilot token

**VS Code impersonation:**
The client mimics the official VS Code Copilot extension by sending:
- `User-Agent: GitHubCopilotChat/0.26.7`
- `editor-version: vscode/1.96.2`
- `editor-plugin-version: copilot-chat/0.26.7`
- `x-github-api-version: 2025-04-01`

### oauth-infra/ (6 files)

Shared OAuth storage framework -- the subset of the shared oauth infrastructure used by Copilot. Unlike Claude/Gemini, Copilot does **not** use the shared PKCE flow (`oauth/auth/`); it has its own Device Code flow in `oauth-flow/auth/`. The shared layer is only needed for token persistence via `GateStorageAdapter`.

| Layer | Files | Purpose |
|-------|------:|---------|
| `storage/` | 5 | `TokenStorage` trait + FileTokenStorage, MemoryTokenStorage, KeyringTokenStorage, CallbackStorage |
| Top-level | 1 | `token.rs` (`TokenInfo` -- the shared token type that `GateStorageAdapter` converts to/from Copilot's own `TokenInfo`) |

**Token mapping in GateStorageAdapter:**
```
Copilot TokenInfo         ->  Gate TokenInfo
  github_token            ->  access_token
  copilot_token           ->  refresh_token
  copilot_expires_at      ->  expires_at
```

### tui-integration/ (4 files)

TUI layer -- drives the Device Code flow from the user's perspective. Unlike Claude/Gemini which share the `OAuthPkceFlow` modal, Copilot uses a dedicated `DeviceCodeFlow` modal with different phases.

| File | Purpose |
|------|---------|
| `views/settings.rs` | 2516 lines -- `SettingsView` with `DeviceCodeFlow` modal: spawns tokio task for device flow + poll loop, displays user_code and verification_uri, shows polling/completing/error states |
| `events.rs` | `DeviceFlowUpdateKind` enum: `Started{user_code, verification_uri}`, `Polling`, `Completing`, `Complete`, `Error(String)` |
| `services.rs` | `save_oauth_provider()` -- persists `ProviderConfig::Copilot` to `config.toml`, `LLMManager` integration |
| `services/oauth.rs` | `classify_copilot_error()` -- maps raw device flow errors to user-friendly messages (expired, denied, network, rate limit) |

**Device Code modal phases:**
```
Completing     -> "Starting device flow..."  (initial, reused as "starting")
Started        -> Shows user_code + verification_uri + "Enter code at github.com/login/device"
Polling        -> "Waiting for authorization..." (background tick)
Completing     -> "Exchanging GitHub token for Copilot token..."
Complete       -> "Authenticated!" (auto-closes, provider registered)
Error          -> Shows classified error message
```

## How Copilot Differs From Claude & Gemini OAuth

| Aspect | Claude OAuth | Gemini OAuth | Copilot OAuth |
|--------|-------------|-------------|---------------|
| **Provider ID** | `"claude"` | `"gemini"` | `"copilot"` |
| **Auth flow** | OAuth 2.0 PKCE | OAuth 2.0 PKCE | Device Code (RFC 8628) |
| **User action** | Copy code from browser | Google account in browser | Enter code at github.com/login/device |
| **Auth endpoint** | claude.ai/oauth/authorize | accounts.google.com | github.com/login/device/code |
| **Token endpoint** | console.anthropic.com | oauth2.googleapis.com | github.com/login/oauth/access_token |
| **Token format** | JSON body | Form-encoded | Form-encoded |
| **Client secret** | Not required | Required | Not required (public client ID) |
| **Local redirect server** | No | Yes (port 51121) | No (polling-based) |
| **Post-auth step** | None | Project discovery | Token exchange (GitHub -> Copilot) |
| **Token tiers** | Single token | Composite (token\|project\|managed) | Two-tier: GitHub (long) + Copilot (short) |
| **Token refresh** | Refresh token grant | Refresh token grant | Re-exchange GitHub token |
| **Copilot token lifetime** | N/A | N/A | ~30 minutes |
| **Refresh buffer** | Standard | Standard | 60 seconds proactive |
| **Provides embeddings** | No | No | **Yes** (text-embedding-3-small/large) |
| **Provides chat** | Yes | Yes | Yes |
| **Format conversion** | Standard Anthropic | Google native + CloudCode | OpenAI + Anthropic bidirectional |
| **TUI modal** | OAuthPkceFlow (shared) | OAuthPkceFlow (shared) | DeviceCodeFlow (dedicated) |
| **Error classification** | None | None | classify_copilot_error() |
| **VS Code impersonation** | No | No | Yes (headers mimic extension) |

## Import Graph

```
tui/views/settings.rs (USER ENTRY POINT)
  |-- CopilotLLMProvider::from_storage_name()
  |     \-- providers/copilot.rs
  |           |-- oauth/copilot/client.rs (CopilotClient<S>)
  |           |     |-- oauth/copilot/auth/{device_flow,token_exchange,refresh,constants}
  |           |     |-- oauth/copilot/api/{chat,embeddings,models,usage}
  |           |     |-- oauth/copilot/models/{auth,chat,embeddings,models,streaming}
  |           |     |-- oauth/copilot/transform/{openai,anthropic}
  |           |     |-- oauth/copilot/storage.rs
  |           |     |     \-- oauth/storage/* (shared TokenStorage + backends)
  |           |     |     \-- oauth/token.rs (shared TokenInfo)
  |           |     \-- oauth/copilot/{config,error}
  |           |-- router/provider.rs (LLMProvider trait)
  |           |-- router/types.rs (ChatRequest, ChatResponse, ChatChunk)
  |           |-- router/error.rs (LLMError)
  |           \-- cost.rs (ProviderPricing, TokenUsage)
  |
  |-- providers/mod.rs (ProviderConfig::Copilot, create_provider())
  |
  |-- tui/events.rs (DeviceFlowUpdateKind)
  |
  |-- tui/services.rs (save_oauth_provider(), LLMManager access)
  |
  \-- services/oauth.rs (classify_copilot_error())
```

## File Count Summary

| Subdir | Files | Layer |
|--------|------:|-------|
| `provider/` | 7 | LLM adapter + router types |
| `oauth-flow/` | 24 | Copilot-specific Device Code client, API, conversion |
| `oauth-infra/` | 6 | Shared token storage framework |
| `tui-integration/` | 4 | Settings UI + events + error classification |
| **Total** | **41** | |
