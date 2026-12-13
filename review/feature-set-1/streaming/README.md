# Streaming

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| Streaming responses | Gap | `stream_chat()` in protocol but all adapters return complete responses; no SSE/WebSocket |

## What TTTTRPS Has Instead

Full streaming support across the LLM routing layer with cancellation, active stream tracking, and an OpenAI-compatible HTTP proxy for providers that don't natively stream.

### LLM Router Streaming

The `LLMRouter` (`router/mod.rs`) manages streaming end-to-end:

1. **Budget check** — rejects if over monthly/daily token limit
2. **Provider selection** — routing strategy picks provider (Priority, CostOptimized, LatencyOptimized, RoundRobin, Random)
3. **Capability check** — verifies `supports_streaming()` before attempting
4. **Stream tracking** — creates `StreamState` entry for active stream management
5. **Spawned task** — streams chunks via `mpsc::Receiver<ChatChunk>`, tracking cancel state
6. **Cleanup** — records metrics (latency, tokens, cost) on completion

### Provider Trait

`LLMProvider::stream_chat()` returns `Result<Receiver<ChatChunk>>`:
- Each `ChatChunk` carries a delta token, role, and optional finish reason
- The caller receives chunks as they arrive, no buffering
- Cancellation is cooperative — caller drops receiver, provider detects and stops

### OpenAI-Compatible Proxy

`proxy.rs` runs a local HTTP server that translates between the OpenAI chat completions API format and TTTTRPS's internal provider interface. This enables:
- Providers that speak OpenAI format to stream natively
- The Meilisearch chat integration to use any provider via a standard API
- External tools to connect to local LLM providers via a standard endpoint

### Supporting Types

| Type | File | Purpose |
|------|------|---------|
| `ChatChunk` | `router/types.rs` | Streaming delta: content, role, finish_reason |
| `ChatRequest` / `ChatResponse` | `router/types.rs` | Full request/response models |
| `LLMError` | `router/error.rs` | Error enum including StreamError, Timeout, BudgetExceeded |
| `RouterConfig` / `RoutingStrategy` | `router/config.rs` | Router configuration with 5 strategies |
| `ProviderStats` | `router/stats.rs` | Per-provider latency, success rate, cost tracking |
| `OpenAIStreamResponse` | `proxy.rs` | SSE-compatible response format |

## Key Files (7)

| File | Purpose |
|------|---------|
| `router/mod.rs` | `LLMRouter` — stream_chat(), stream tracking, cancellation, fallback |
| `router/provider.rs` | `LLMProvider` trait — stream_chat() method definition |
| `router/types.rs` | `ChatChunk`, `ChatRequest`, `ChatResponse`, `ChatMessage` |
| `router/error.rs` | `LLMError` enum |
| `router/config.rs` | `RouterConfig`, `RoutingStrategy` |
| `router/stats.rs` | `ProviderStats` — latency and cost tracking |
| `proxy.rs` | `LLMProxyService` — OpenAI-compatible HTTP proxy with SSE streaming |

## How It Differs From BONES

BONES defines `stream_chat()` in the `LLMClient` protocol, but no adapter implements it — all return complete responses. TTTTRPS has:

- **Working streaming** across 13 providers (those that support it)
- **Cancellation** — drop the receiver to stop generation mid-stream
- **Active stream tracking** — router knows which streams are in-flight
- **Metrics** — streaming latency, token count, and cost recorded per stream
- **Proxy translation** — OpenAI SSE format bridged to native provider formats
- **Budget enforcement** — streams respect the same cost limits as synchronous calls
