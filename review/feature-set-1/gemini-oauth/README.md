# Gemini OAuth

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| `VertexLLMClient` | Stub | Config/env-vars exist; `complete()` raises `NotImplementedError` |

## What TTTTRPS Has Instead

A complete Gemini provider implementation with OAuth 2.0 PKCE authentication, full API client, request/response transformation, SSE streaming, and tool-use support. This is not a Vertex AI client (GCP service account auth) — it authenticates via Google Cloud OAuth for direct user access.

### GeminiProvider

`providers/gemini.rs` implements the `LLMProvider` trait using the OAuth-authenticated client. Supports:
- Synchronous chat completions
- Streaming chat via SSE
- Model selection (gemini-2.0-flash, gemini-1.5-pro, etc.)
- Tool/function calling
- Health checking

### OAuth 2.0 PKCE Flow

The `oauth/gemini/auth/` module implements the full OAuth dance:
1. Generate PKCE code verifier + challenge
2. Open browser to Google authorization URL
3. Local callback server receives authorization code
4. Exchange code for access + refresh tokens
5. Automatic token refresh on expiry
6. Project selection for Cloud billing context

### Request/Response Transformation

The `convert/` module handles bidirectional translation between TTTTRPS's internal `ChatRequest`/`ChatResponse` types and Google's Gemini API format:

| Module | Purpose |
|--------|---------|
| `convert/request.rs` | `ChatRequest` → Gemini `GenerateContentRequest` |
| `convert/response.rs` | Gemini `GenerateContentResponse` → `ChatResponse` |
| `convert/content.rs` | Message/content block transformation |
| `convert/schema.rs` | JSON Schema → Gemini schema format |
| `convert/thinking.rs` | Thinking/reasoning token handling |

### API Models

The `models/` module defines the full Gemini API type system:

| Module | Purpose |
|--------|---------|
| `models/request.rs` | `GenerateContentRequest`, generation config |
| `models/response.rs` | `GenerateContentResponse`, candidates, safety ratings |
| `models/content.rs` | Content parts: text, inline data, function calls, tool results |
| `models/tools.rs` | Tool definitions, function declarations, tool choice |
| `models/stream.rs` | SSE streaming response types |
| `models/google.rs` | Google-internal types (discovery, token exchange) |

### Transport Layer

| Module | Purpose |
|--------|---------|
| `transport/http.rs` | Authenticated HTTP client with token injection |
| `transport/sse.rs` | Server-Sent Events parser for streaming responses |

## Key Files (25)

- `core/llm/providers/gemini.rs` — `GeminiProvider` LLMProvider implementation
- `oauth/gemini/` — 24 files: client, auth (3), convert (6), models (7), transport (3), plus error, constants, mod

## How It Differs From BONES

BONES `VertexLLMClient`:
```python
class VertexLLMClient(LLMClient):
    def complete(self, request: ChatRequest) -> ChatResponse:
        raise NotImplementedError
```

TTTTRPS Gemini provider:
- **Full OAuth 2.0 PKCE** — no GCP service account or API key needed; users authenticate via browser
- **Streaming** — real SSE streaming, not buffered responses
- **Tool use** — function calling with schema translation
- **Automatic token refresh** — seamless re-authentication
- **Type-safe transformations** — bidirectional conversion between internal and Gemini types
- **Project selection** — handles Google Cloud project context for billing
