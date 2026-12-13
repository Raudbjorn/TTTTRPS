# Claude OAuth Provider

Complete import closure for authenticating against Claude via OAuth 2.0 PKCE and enabling the Claude provider in the LLM router. This is the **OAuth-based** Claude provider (no API key) — distinct from the "anthropic" provider which uses a standard API key.

## End-to-End Flow

```
User opens Settings → Add Provider → selects "Claude (OAuth)"
    |
    v
[1] save_oauth_provider()                          ← tui-integration/
    Persists ProviderConfig::Claude to config.toml
    (no secret — tokens use their own TokenStorage)
    |
    v
[2] start_oauth_pkce_flow()                        ← tui-integration/
    |-- ClaudeProvider::from_storage_name("auto")   ← provider/
    |-- start_oauth_flow_with_state()               ← provider/ → oauth-flow/
    |     |-- OAuthFlow::start()                    ← oauth-infra/
    |     |     |-- Pkce::generate()                (code_verifier + SHA256 challenge)
    |     |     |-- ClaudeProvider::build_auth_url() ← oauth-infra/providers/claude.rs
    |     |     |     (includes ?code=true — Claude-specific)
    |     |     \-- Returns (auth_url, OAuthFlowState{pkce, state})
    |     \-- Returns (auth_url, verifier, state)
    |-- open::that(&auth_url)                       (opens browser)
    |-- Sends AppEvent::OAuthFlowResult → TUI
    |
    v
[3] User authenticates at claude.ai/oauth/authorize
    → Anthropic redirects to console.anthropic.com/oauth/code/callback
    → User copies authorization code
    |
    v
[4] User pastes code in TUI modal, presses Enter
    |
    v
[5] complete_oauth_pkce()                           ← tui-integration/
    |-- ClaudeProvider::complete_oauth_flow_with_verifier(code, verifier, state)
    |     |-- ClaudeClient → oauth/claude/auth.rs
    |     |     |-- OAuthFlow::exchange_code()       ← oauth-infra/
    |     |     |     |-- ClaudeProvider::exchange_code()  ← oauth-infra/providers/claude.rs
    |     |     |           |-- POST https://console.anthropic.com/v1/oauth/token
    |     |     |           |   (JSON body — NOT form-encoded; Claude-specific)
    |     |     |           |-- Parses TokenResponse → TokenInfo
    |     |     |           \-- Returns access_token + refresh_token + expiry
    |     |     \-- TokenStorage::save_token()        ← oauth-infra/storage/
    |     |           (FileTokenStorage → ~/.local/share/ttrpg-assistant/oauth-tokens.json
    |     |            or KeyringTokenStorage → system keyring)
    |     \-- Returns Ok(())
    |-- llm.remove_provider("claude")               (remove stale)
    |-- ProviderConfig::Claude.create_provider()    ← provider/
    |     \-- ClaudeProvider::from_storage_name()
    |-- llm.add_provider(fresh)                     (register with router)
    |-- Sends AppEvent::OAuthFlowComplete → TUI
    |
    v
[6] Provider is live — router.chat()/stream_chat() use it
    |-- On each request: ClaudeClient checks token expiry
    |-- If expired: automatic refresh via ClaudeProvider::refresh_token()
    |     (JSON body, same endpoint, uses refresh_token)
    |-- Tokens persisted after each refresh
```

## Subdirectories

### provider/ (7 files)

The `ClaudeProvider` LLM adapter — bridges the Claude OAuth client into the `LLMProvider` trait used by the router.

| File | Purpose |
|------|---------|
| `providers/claude.rs` | `ClaudeProvider` (1203 lines) — `LLMProvider` impl, `ClaudeClientTrait` abstraction over storage backends, `StorageBackend` enum (File/Keyring/Memory/Auto), OAuth flow methods, message conversion, streaming, tool-use support, cost tracking |
| `providers/mod.rs` | `ProviderConfig` enum (913 lines) — `Claude` variant with `storage_backend`/`model`/`max_tokens`, `create_provider()` factory, `PROVIDERS` metadata table, `from_parts()`, `AuthMethod::OAuthPkce` |
| `router/provider.rs` | `LLMProvider` trait — the interface `ClaudeProvider` implements |
| `router/types.rs` | `ChatRequest`, `ChatResponse`, `ChatChunk`, `MessageRole` — types used in the trait |
| `router/error.rs` | `LLMError` — includes `AuthError` variant for OAuth failures |
| `cost.rs` | `ProviderPricing`, `TokenUsage` — cost tracking per model |
| `health.rs` | `HealthTracker`, `CircuitState` — health check (Claude: `is_authenticated()`) |

**Key design: type-erased storage backends**

`ClaudeProvider` abstracts over token storage via `ClaudeClientTrait`:
```rust
trait ClaudeClientTrait: Send + Sync {
    async fn is_authenticated(&self) -> Result<bool>;
    async fn start_oauth_flow(&self) -> Result<String>;
    async fn send_message(...) -> Result<MessagesResponse>;
    async fn stream_message(...) -> Result<Receiver<Result<StreamEvent>>>;
    // ...
}
```

Three concrete wrappers implement it: `FileStorageClient`, `KeyringStorageClient`, `MemoryStorageClient`. The `StorageBackend::Auto` mode tries keyring first, falls back to file.

### oauth-flow/ (6 files)

Claude-specific OAuth client — the API layer that speaks to Anthropic's endpoints.

| File | Purpose |
|------|---------|
| `mod.rs` | Module root, re-exports `ClaudeClient`, `OAuthFlow`, `FileTokenStorage`, `MemoryTokenStorage`, etc. |
| `client.rs` | `ClaudeClient<S: TokenStorage>` — builder-pattern API client with `messages()` builder, streaming, automatic token refresh |
| `auth.rs` | `OAuthFlow` + `OAuthFlowState` + `OAuthConfig` — PKCE flow state machine, code exchange, token refresh delegation |
| `models.rs` | API types: `Message`, `ContentBlock`, `MessagesResponse`, `StreamEvent`, `Tool`, `ToolChoice`, `TokenInfo`, `Role`, `Usage` |
| `error.rs` | Claude-specific error types |
| `transform.rs` | Request/response transforms: `create_headers()`, `create_streaming_headers()`, `transform_request()`, model alias resolution |

**Claude API quirks handled here:**
- Token endpoint expects **JSON body** (not form-encoded like most OAuth providers)
- Auth URL requires **`?code=true`** parameter
- No `client_secret` — PKCE-only
- Redirect uses Anthropic's hosted callback (`console.anthropic.com/oauth/code/callback`), no local server needed
- Composite token format with optional project IDs

### oauth-infra/ (17 files)

Shared OAuth 2.0 framework used by Claude (also reused by Gemini and Copilot providers).

| Layer | Files | Purpose |
|-------|------:|---------|
| `auth/` | 5 | `OAuthConfig` (builder with presets: `::claude()`, `::gemini()`), `Pkce` (SHA256 challenge generation), `OAuthFlow` (state machine: start → exchange → store), `OAuthFlowState` (PKCE + CSRF state) |
| `storage/` | 5 | `TokenStorage` trait + 4 backends: `FileTokenStorage` (~/.local/share/...), `MemoryTokenStorage`, `KeyringTokenStorage` (GNOME Keyring / macOS Keychain), `CallbackStorage` (lazy load) |
| `providers/` | 2 | `OAuthProvider` trait + `ClaudeProvider` impl (auth URL builder, JSON token exchange, JSON token refresh) |
| Top-level | 5 | `mod.rs` (module root), `token.rs` (`TokenInfo` with expiry tracking, `time_until_expiry()`, `with_project_ids()`), `error.rs` (`Error`, `AuthError`), `client.rs` (high-level OAuth client), `callback_server.rs` (local HTTP callback server — used by Gemini, not Claude) |

**Token lifecycle:**
```
Pkce::generate() → (verifier, challenge)
  → build_auth_url(challenge, state)
  → user authorizes in browser
  → exchange_code(code, verifier) → TokenInfo{access_token, refresh_token, expires_at}
  → TokenStorage::save_token("claude", token_info)
  → on expiry: refresh_token(refresh_token) → new TokenInfo → save
```

### tui-integration/ (3 files)

TUI layer that drives the OAuth flow from the user's perspective.

| File | Purpose |
|------|---------|
| `views/settings.rs` | 2516 lines — `SettingsView` with `OAuthPkceFlow` modal: phases (Exchanging → WaitingForCode → Exchanging → Success/Error), keyboard handling (Enter to submit code, Ctrl-V to paste, Esc to cancel), code input field with clipboard support |
| `events.rs` | `AppEvent::OAuthFlowResult` (carries `OAuthStarted{auth_url, verifier, state}`), `AppEvent::OAuthFlowComplete` (success/failure) |
| `services.rs` | `Services::save_oauth_provider()` — persists `ProviderConfig::Claude` to `config.toml` (no secrets), `LLMManager` integration for provider registration |

**OAuth modal phases:**
```
Exchanging     → "Starting OAuth flow..."
WaitingForCode → Shows auth URL + code input field
Exchanging     → "Exchanging code for tokens..."
Success        → "Authenticated!" (auto-closes)
Error          → Shows error message
```

## Import Graph

```
tui/views/settings.rs (USER ENTRY POINT)
  |-- ClaudeProvider::from_storage_name()
  |     \-- providers/claude.rs
  |           |-- oauth/claude/client.rs (ClaudeClient<S>)
  |           |     |-- oauth/claude/auth.rs → oauth/auth/{flow,config,pkce,state}
  |           |     |-- oauth/claude/models.rs (Message, MessagesResponse, StreamEvent, ...)
  |           |     |-- oauth/claude/transform.rs (headers, request transform)
  |           |     |-- oauth/providers/claude.rs (PROVIDER_ID, exchange_code, refresh_token)
  |           |     \-- oauth/storage/* (TokenStorage trait + backends)
  |           |-- router/provider.rs (LLMProvider trait)
  |           |-- router/types.rs (ChatRequest, ChatResponse, ChatChunk)
  |           |-- router/error.rs (LLMError)
  |           \-- cost.rs (ProviderPricing, TokenUsage)
  |
  |-- providers/mod.rs (ProviderConfig::Claude, create_provider(), PROVIDERS table)
  |
  |-- tui/events.rs (AppEvent::OAuthFlowResult, OAuthFlowComplete, OAuthStarted)
  |
  \-- tui/services.rs (save_oauth_provider(), LLMManager access)
        |-- oauth/token.rs (leaf)
        |-- oauth/error.rs (leaf)
        |-- oauth/mod.rs (re-exports)
        \-- oauth/callback_server.rs (not used by Claude — included for completeness)
```

## How Claude Differs From Other Providers

| Aspect | API Key Providers (anthropic, openai, ...) | Claude OAuth |
|--------|---------------------------------------------|-------------|
| **Auth** | API key stored in system keyring | OAuth 2.0 PKCE tokens in file/keyring |
| **Setup** | Paste API key in settings | Browser-based OAuth flow |
| **Cost** | User's API key, their billing | Anthropic's free-tier inference |
| **Token refresh** | N/A | Automatic, transparent |
| **Provider ID** | `"anthropic"` | `"claude"` |
| **ProviderConfig** | `Anthropic { api_key, model, ... }` | `Claude { storage_backend, model, max_tokens }` |

## File Count Summary

| Subdir | Files | Layer |
|--------|------:|-------|
| `provider/` | 7 | LLM adapter + router types |
| `oauth-flow/` | 6 | Claude-specific OAuth client |
| `oauth-infra/` | 17 | Shared OAuth framework |
| `tui-integration/` | 3 | Settings UI + events + wiring |
| **Total** | **33** | |
