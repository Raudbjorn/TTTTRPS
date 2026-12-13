# Gemini OAuth Provider

Complete import closure for authenticating against Gemini via Google OAuth 2.0 PKCE and enabling the Gemini provider in the LLM router. This is the **OAuth-based** Gemini provider (no API key) — distinct from the "google" provider which uses a standard Google AI Studio API key.

## End-to-End Flow

```
User opens Settings → Add Provider → selects "Gemini (OAuth)"
    |
    v
[1] save_oauth_provider()                          ← tui-integration/
    Persists ProviderConfig::Gemini to config.toml
    |
    v
[2] start_oauth_pkce_flow()                        ← tui-integration/
    |-- GeminiProvider::from_storage_name("auto")   ← provider/
    |-- start_oauth_flow()                          ← provider/ → oauth-flow/
    |     |-- OAuthFlow::start()                    ← oauth-flow/auth/flow.rs
    |     |     |-- generate_pkce() → (verifier, challenge)
    |     |     |-- generate_state() → CSRF token
    |     |     |-- build_authorization_url()        ← oauth-flow/auth/oauth.rs
    |     |     |     (includes access_type=offline, prompt=consent)
    |     |     |-- Starts local callback server     ← oauth-infra/callback_server.rs
    |     |     |     (HTTP server on port 51121)
    |     |     \-- Returns (auth_url, OAuthFlowState)
    |     \-- Returns (auth_url, flow_state)
    |-- open::that(&auth_url)                       (opens browser)
    |-- Sends AppEvent::OAuthFlowResult → TUI
    |
    v
[3] User authenticates at accounts.google.com
    → Google redirects to http://127.0.0.1:51121/callback
    → Local callback server captures authorization code
    → TUI receives code automatically (OR user pastes manually)
    |
    v
[4] complete_oauth_pkce()                           ← tui-integration/
    |-- GeminiProvider::complete_oauth_flow_with_verifier(code, verifier, state)
    |     |-- CloudCodeClient → oauth/gemini/auth/flow.rs
    |     |     |-- exchange_code()                  ← oauth-flow/auth/oauth.rs
    |     |     |     |-- POST https://oauth2.googleapis.com/token
    |     |     |     |   (form-encoded body WITH client_secret)
    |     |     |     |-- Parses TokenResponse → TokenInfo
    |     |     |     \-- Returns access_token + refresh_token + expiry
    |     |     |-- discover_project()               ← oauth-flow/auth/project.rs
    |     |     |     |-- GET https://cloudresourcemanager.googleapis.com/...
    |     |     |     |-- Finds GCP project with Cloud Code API enabled
    |     |     |     |-- Discovers subscription tier (free/standard/premium)
    |     |     |     \-- Embeds project_id into token as composite format
    |     |     \-- TokenStorage::save_token()        ← oauth-infra/storage/
    |     \-- Returns Ok(())
    |-- llm.remove_provider("gemini")               (remove stale)
    |-- ProviderConfig::Gemini.create_provider()    ← provider/
    |-- llm.add_provider(fresh)                     (register with router)
    |-- Sends AppEvent::OAuthFlowComplete → TUI
    |
    v
[5] Provider is live — router.chat()/stream_chat() use it
    |-- CloudCodeClient builds Google-native API requests
    |     |-- convert_request()  ← Content → GoogleRequest   (oauth-flow/convert/)
    |     |-- HttpClient sends to generativelanguage.googleapis.com
    |     |-- convert_response() ← GoogleResponse → MessagesResponse
    |-- On token expiry: automatic refresh via GeminiProvider::refresh_token()
    |     (form-encoded, with client_secret, same token endpoint)
```

## Subdirectories

### provider/ (7 files)

The `GeminiProvider` LLM adapter — bridges the Cloud Code client into the `LLMProvider` trait.

| File | Purpose |
|------|---------|
| `providers/gemini.rs` | `GeminiProvider` (1323 lines) — `LLMProvider` impl, `GeminiClientTrait` abstraction over storage backends, `GeminiStorageBackend` enum, OAuth flow methods, message conversion, SSE streaming, tool-use, cost tracking |
| `providers/mod.rs` | `ProviderConfig` enum (913 lines) — `Gemini` variant with `storage_backend`/`model`/`max_tokens`, `create_provider()` factory, `PROVIDERS` metadata table |
| `router/provider.rs` | `LLMProvider` trait — the interface `GeminiProvider` implements |
| `router/types.rs` | `ChatRequest`, `ChatResponse`, `ChatChunk`, `MessageRole` |
| `router/error.rs` | `LLMError` — includes `AuthError` variant |
| `cost.rs` | `ProviderPricing`, `TokenUsage` — cost tracking per model |
| `health.rs` | `HealthTracker`, `CircuitState` — health check (Gemini: `is_authenticated()`) |

### oauth-flow/ (24 files)

Gemini-specific OAuth client — the full API layer for Google's Cloud Code endpoints. Much larger than Claude's (6 files) because it includes a complete request/response transformation pipeline and its own SSE transport.

| Layer | Files | Purpose |
|-------|------:|---------|
| Top-level | 4 | `mod.rs` (module root + re-exports), `client.rs` (`CloudCodeClient<S>` — builder-pattern API client with messages builder, streaming, project discovery), `constants.rs` (OAuth config, model families, thinking model detection, API endpoints), `error.rs` (error types including `AuthError`) |
| `auth/` | 4 | `flow.rs` (`OAuthFlow` state machine — start, exchange, store, auto-refresh), `oauth.rs` (PKCE generation, auth URL builder, code exchange, token refresh), `project.rs` (GCP project discovery — finds project with Cloud Code API, determines subscription tier), `mod.rs` |
| `convert/` | 6 | Bidirectional transformation between TTTTRPS types and Google's API format: `request.rs` (MessagesRequest → GoogleRequest), `response.rs` (GoogleResponse → MessagesResponse), `content.rs` (ContentBlock ↔ Google Part), `schema.rs` (JSON Schema → Google Schema), `thinking.rs` (thinking/reasoning token handling with signature caching), `mod.rs` |
| `models/` | 7 | Full Google API type system: `request.rs` (Message, MessagesRequest, Role), `response.rs` (MessagesResponse, StopReason, Usage), `content.rs` (ContentBlock, ImageSource, ToolResultContent), `tools.rs` (Tool, FunctionDeclaration, ToolChoice), `stream.rs` (StreamEvent, ContentDelta, PartialMessage), `google.rs` (GoogleRequest, GoogleResponse, Content, Part — the native Google types), `mod.rs` |
| `transport/` | 3 | `http.rs` (authenticated HTTP client — token injection, request ID generation, CloudCodeWrapper response parsing), `sse.rs` (Server-Sent Events parser — chunk assembly, thinking block detection, signature deduplication), `mod.rs` |

**Gemini-specific complexity handled here:**
- **Two model families** — Gemini native + Claude-via-Cloud-Code, each with different API paths and capabilities
- **Thinking models** — Extended reasoning with thinking budget, signature tokens, and signature caching
- **Project discovery** — After initial auth, discovers the GCP project and subscription tier
- **Composite tokens** — `access_token|project_id|managed_project_id` format for project context
- **CloudCodeWrapper** — Google wraps responses in an envelope with `cloudCode.v1` prefix

### oauth-infra/ (17 files)

Shared OAuth 2.0 framework — identical to the `oauth-claude/oauth-infra/` extraction. Key difference in usage: Gemini **uses the local callback server** (`callback_server.rs`) and **requires a client_secret**, while Claude uses neither.

| Layer | Files | Purpose |
|-------|------:|---------|
| `auth/` | 5 | `OAuthConfig` builder, `Pkce` generation, `OAuthFlow` state machine, `OAuthFlowState` |
| `storage/` | 5 | `TokenStorage` trait + FileTokenStorage, MemoryTokenStorage, KeyringTokenStorage, CallbackStorage |
| `providers/` | 2 | `OAuthProvider` trait + `GeminiProvider` impl (auth URL with `access_type=offline` + `prompt=consent`, form-encoded token exchange with `client_secret`) |
| Top-level | 5 | `mod.rs`, `token.rs` (TokenInfo with project IDs), `error.rs`, `client.rs`, `callback_server.rs` (local HTTP server for OAuth redirect — **actively used by Gemini**) |

### tui-integration/ (3 files)

TUI layer — identical files to `oauth-claude/tui-integration/`. The same `OAuthPkceFlow` modal handles both Claude and Gemini; provider dispatch happens inside `start_oauth_pkce_flow()` and `complete_oauth_pkce()`.

| File | Purpose |
|------|---------|
| `views/settings.rs` | `SettingsView` with `OAuthPkceFlow` modal — phases, keyboard handling, code input |
| `events.rs` | `AppEvent::OAuthFlowResult`, `OAuthFlowComplete`, `OAuthStarted` |
| `services.rs` | `save_oauth_provider()`, `LLMManager` integration |

## How Gemini Differs From Claude OAuth

| Aspect | Claude OAuth | Gemini OAuth |
|--------|-------------|-------------|
| **Provider ID** | `"claude"` | `"gemini"` |
| **OAuth module** | `oauth/claude/` (6 files) | `oauth/gemini/` (24 files) |
| **Auth endpoint** | `claude.ai/oauth/authorize` | `accounts.google.com/o/oauth2/v2/auth` |
| **Token endpoint** | `console.anthropic.com/v1/oauth/token` | `oauth2.googleapis.com/token` |
| **Token request format** | JSON body | Form-encoded (standard) |
| **Client secret** | Not required (PKCE-only) | Required (even with PKCE) |
| **Redirect** | Anthropic's hosted callback | Local server on port 51121 |
| **Auth URL extras** | `?code=true` | `access_type=offline&prompt=consent` |
| **Post-auth step** | None | Project discovery (GCP project + subscription tier) |
| **Token format** | Simple | Composite: `token\|project_id\|managed_project_id` |
| **Model access** | Claude models only | Gemini + Claude-via-Cloud-Code |
| **Thinking support** | Via native API | Thinking budget + signature caching |
| **Transport** | Direct HTTP | Custom HttpClient + SSE parser |
| **Response wrapping** | Standard Anthropic format | CloudCodeWrapper envelope |

## Import Graph

```
tui/views/settings.rs (USER ENTRY POINT)
  |-- GeminiProvider::from_storage_name()
  |     \-- providers/gemini.rs
  |           |-- oauth/gemini/client.rs (CloudCodeClient<S>)
  |           |     |-- oauth/gemini/auth/{flow,oauth,project}
  |           |     |     |-- oauth/auth/{flow,config,pkce,state} (shared)
  |           |     |     |-- oauth/providers/gemini.rs
  |           |     |     |-- oauth/storage/* (shared)
  |           |     |     \-- oauth/callback_server.rs (local HTTP server)
  |           |     |-- oauth/gemini/convert/{content,request,response,schema,thinking}
  |           |     |-- oauth/gemini/models/{content,google,request,response,stream,tools}
  |           |     |-- oauth/gemini/transport/{http,sse}
  |           |     \-- oauth/gemini/constants.rs
  |           |-- router/provider.rs (LLMProvider trait)
  |           |-- router/types.rs (ChatRequest, ChatResponse, ChatChunk)
  |           |-- router/error.rs (LLMError)
  |           \-- cost.rs (ProviderPricing, TokenUsage)
  |
  |-- providers/mod.rs (ProviderConfig::Gemini, create_provider())
  |
  |-- tui/events.rs (AppEvent::OAuthFlowResult, OAuthFlowComplete)
  |
  \-- tui/services.rs (save_oauth_provider(), LLMManager access)
```

## File Count Summary

| Subdir | Files | Layer |
|--------|------:|-------|
| `provider/` | 7 | LLM adapter + router types |
| `oauth-flow/` | 24 | Gemini-specific OAuth client, conversion, transport |
| `oauth-infra/` | 17 | Shared OAuth framework |
| `tui-integration/` | 3 | Settings UI + events + wiring |
| **Total** | **51** | |
