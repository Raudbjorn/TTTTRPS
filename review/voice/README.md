# Voice Generation: Cross-Codebase Evolution & BONES Gap Analysis

Comprehensive extraction of voice/TTS generation systems across 15 codebases (7 distinct implementations), tracing the evolution from a 439-line standalone crate to a 8,030-line multi-provider system with priority queuing, LRU caching, voice profiles, and automated provider installation.

**BONES status:** Voice is defined as a protocol interface (`_draft.py`: `VoiceProfile`, `regenerate_voice`) with zero implementation. This is a complete gap.

## Evolution Timeline

```
aural-crate (439 lines)
  Standalone Rust crate. ElevenLabs only.
  Provider trait + types. No queue, no cache, no profiles.
       |
       | concept validated
       v
rust-stub (769 lines)                     python-mcp (4,300 lines)
  TTTRPS-2 Tauri skeleton.                  TTTRPS-2 Python MCP server.
  4 providers, VoiceManager,                6 providers, async queue,
  no queue/cache/profiles.                  disk cache, emotion control,
       |                                    health tracking, MCP tools,
       | Rust implementation grows          voice profile mapper.
       v                                         |
rust-pre-queue (7,878 lines)                     | (independent branch)
  10 providers, cache, profiles,                 v
  presets, detection. No queue.            BONES _draft.py protocol
  Leptos voice settings UI.                  (interface only, 0 impl)
       |
       | queue system added (TASK-025)
       v
rust-full (8,030 lines)
  meili-dev / TTRPS-meili-migration / refactor branches.
  Priority queue (binary heap), job history,
  Tauri event emission, retry logic.
       |
       | ported to TUI
       v
rust-tui (8,642 lines)
  TTTTRPS current repo.
  Same system + voice_queue.rs (alternative VecDeque queue).
```

## Codebase Provenance

| Hash | Files | Lines | Codebases | Stage |
|------|------:|------:|-----------|-------|
| — | 6 | 439 | `aural/crates/aural/src/` | Standalone crate |
| `a307b05d` | 8 | 769 | `TTTRPS-2/src-tauri/` | Early Rust stub |
| — | 11 | 4,300 | `TTTRPS-2/original-project/` | Python MCP server |
| `cba954e8` | 22 | 7,878 | `proxies/add-gemini/` | Pre-queue Rust |
| `df8e83f6` | 22 | 7,896 | `tttrps-main/` | Pre-queue variant |
| `c6959fca` | 22 | 7,896 | `TTTRPS-planning/` | Pre-queue variant |
| `3aa61f65` | 22 | 7,896 | `AI-RPG/remove-claude/` | Pre-queue + Leptos UI |
| `10a3bfce` | 26 | 8,030 | `meili-dev/TTTRPS/`, `TTRPS-meili-migration/`, `refactor/models/`, `refactor/meilisearch_pipeline/`, `TTTTRPS/TTTRPS/` | Full Rust (5 copies) |
| `08fe6a95` | 26 | 8,030 | `TTTRPS/` | Full Rust (minor variant) |
| `24f24fbe` | 27 | 8,642 | `TTTTRPS/src/core/voice/` | TUI port (current) |

---

## Subdirectories

### 1. rust-full/ (26 files, 8,030 lines)

The most complete Rust implementation. Source: `meili-dev/TTTRPS/src-tauri/src/core/voice/`.

| File | Lines | Purpose |
|------|------:|---------|
| **Core** | | |
| `mod.rs` | 50 | Module root, re-exports |
| `types.rs` | 530 | `VoiceConfig`, `SynthesisRequest`, `Voice`, `UsageInfo`, `OutputFormat` |
| `manager.rs` | 580 | `VoiceManager` — provider registry, synthesis dispatch, config management |
| **Providers (12 files)** | | |
| `providers/mod.rs` | 80 | `VoiceProvider` trait: `synthesize()`, `list_voices()`, `check_usage()` |
| `providers/elevenlabs.rs` | 450 | ElevenLabs cloud TTS (v3, multilingual_v2, flash_v2_5, turbo_v2_5) |
| `providers/openai.rs` | 320 | OpenAI TTS (tts-1, tts-1-hd) |
| `providers/fish_audio.rs` | 380 | Fish Audio cloud TTS |
| `providers/piper.rs` | 350 | Piper local TTS (ONNX models) |
| `providers/ollama.rs` | 280 | Ollama local TTS |
| `providers/chatterbox.rs` | 260 | Chatterbox local TTS |
| `providers/gpt_sovits.rs` | 300 | GPT-SoVits local TTS (voice cloning) |
| `providers/xtts_v2.rs` | 280 | Coqui XTTS v2 local TTS (voice cloning) |
| `providers/fish_speech.rs` | 260 | Fish Speech local TTS |
| `providers/dia.rs` | 240 | Dia local TTS |
| `providers/coqui.rs` | 250 | Coqui TTS local |
| **Queue (5 files, TASK-025)** | | |
| `queue/mod.rs` | 180 | `SynthesisQueue` — binary heap priority queue with job management |
| `queue/types.rs` | 220 | `SynthesisJob`, `JobStatus`, `QueueConfig`, `QueueStats` |
| `queue/worker.rs` | 280 | `QueueWorker` — poll-based job processor with concurrency control |
| `queue/events.rs` | 150 | `QueueEventEmitter` trait, Tauri event types (submitted/started/completed/failed) |
| `queue/tests.rs` | 350 | Queue integration tests |
| **Support** | | |
| `cache.rs` | 900 | `AudioCache` — LRU with disk storage, SHA256 keys, tag-based retrieval, size tracking |
| `profiles.rs` | 680 | `VoiceProfile`, `VoiceProfileManager` — CRUD with NPC linking, usage stats |
| `presets.rs` | 600 | 13+ built-in DM personas (Wise Sage, Booming Commander, Mysterious Oracle, ...) |
| `detection.rs` | 320 | Provider detection — probes local endpoints for running TTS services |
| `download.rs` | 970 | Piper voice downloader — Hugging Face model fetching with progress |
| `install.rs` | 1,050 | Provider installation checker — `InstallStatus`, `InstallMethod`, system requirements |

**Provider trait:**

```rust
#[async_trait]
pub trait VoiceProvider: Send + Sync {
    fn id(&self) -> &'static str;
    async fn synthesize(&self, request: &SynthesisRequest) -> Result<Vec<u8>>;
    async fn list_voices(&self) -> Result<Vec<Voice>>;
    async fn check_usage(&self) -> Result<UsageInfo>;
}
```

**Queue architecture:**

```
SynthesisQueue
  ├── BinaryHeap<PrioritizedJob>     (pending, ordered by priority)
  ├── HashMap<JobId, SynthesisJob>   (all jobs by ID)
  ├── HashMap<JobId, SynthesisJob>   (currently processing)
  ├── VecDeque<SynthesisJob>         (job history, configurable limit)
  └── QueueStats                     (avg time, priority counts)

Priority: Urgent > High > Normal > Batch > Low

QueueWorker
  ├── poll_interval_ms (rate limiting)
  ├── max_concurrent (bounded parallelism)
  └── QueueEventEmitter (Tauri events or NoopEmitter)
```

**Cache design:**

```
AudioCache (LRU, default 500 MB)
  Key: SHA256(text + provider + voice_id + settings)
  Entry:
    ├── path (disk location)
    ├── size_bytes
    ├── duration_ms
    ├── format (OutputFormat)
    ├── profile_id
    ├── access_count
    ├── last_accessed
    ├── created_at
    └── tags: Vec<String> (session_id, npc_id, campaign_id)
```

---

### 2. rust-tui/ (27 files, 8,642 lines)

TUI port of rust-full, plus `voice_queue.rs` — an alternative simpler queue using `VecDeque`.

**Source:** `TTTTRPS/src/core/voice/` + `TTTTRPS/src/core/voice_queue.rs`

Identical to rust-full except:
- `voice_queue.rs` (640 lines) — simplified queue with `VecDeque` instead of `BinaryHeap`, `VoiceJob` enum, simpler status tracking. Likely a TUI-specific alternative that doesn't depend on Tauri events.

---

### 3. python-mcp/ (11 files, 4,300 lines)

Python implementation with MCP tool integration, emotion control, and health tracking.

**Source:** `TTTRPS-2/original-project/src/voice_synthesis/`

| File | Lines | Purpose |
|------|------:|---------|
| `__init__.py` | 80 | Module exports |
| `voice_manager.py` | 850 | `VoiceManager` — provider registry, synthesis dispatch, pre-generation queue |
| `abstract_voice_provider.py` | 380 | `AbstractVoiceProvider` — async base with health tracking |
| `models.py` | 650 | `VoiceRequest`, `VoiceResponse`, `VoiceProfile`, `VoiceEmotion` (11 emotions), `AudioFormat`, `PreGenerationJob` |
| `voice_profile_mapper.py` | 520 | Personality traits -> voice parameters (pitch, energy, speed, roughness). NPC role -> voice characteristics |
| `audio_cache_manager.py` | 480 | `AudioCacheManager` — disk cache with JSON index, tag-based retrieval, max_age cleanup |
| `mcp_tools.py` | 350 | MCP `@mcp.tool()` registrations for synthesis, profile management, cache operations |
| `providers/elevenlabs_provider.py` | 420 | ElevenLabs with emotion-based stability settings, default voices by gender/age |
| `providers/fish_audio_provider.py` | 340 | Fish Audio with emotion text markers |
| `providers/ollama_tts_provider.py` | 280 | Ollama/Orpheus with 8 voice presets + emotion tags |
| `providers/__init__.py` | 50 | Provider exports |

**Provider base:**

```python
class AbstractVoiceProvider(ABC):
    async def synthesize(request: VoiceRequest, profile: VoiceProfile) -> VoiceResponse
    async def stream_synthesize(...) -> AsyncGenerator[StreamingAudioChunk]
    async def health_check() -> VoiceProviderHealth
```

**Unique features not in Rust versions:**
- **Emotion control** — 11 emotions (NEUTRAL, HAPPY, SAD, ANGRY, FEARFUL, EXCITED, MYSTERIOUS, AUTHORITATIVE, WHIMSICAL, OMINOUS, CALM) mapped to provider-specific parameters
- **Streaming synthesis** — `stream_synthesize()` returns `AsyncGenerator[StreamingAudioChunk]`
- **Health tracking** — per-provider uptime percentage, avg latency, error counts, rate limit reset times
- **Voice profile mapper** — automatic personality-to-voice parameter conversion (tone -> emotion, traits -> pitch/speed/roughness)
- **MCP tool integration** — voice operations exposed as MCP tools
- **Lazy provider imports** — avoids loading SDK dependencies until needed

**Emotion mapping (ElevenLabs):**

```python
EMOTION_STABILITY = {
    VoiceEmotion.NEUTRAL: 0.5,
    VoiceEmotion.HAPPY: 0.3,
    VoiceEmotion.ANGRY: 0.2,
    VoiceEmotion.FEARFUL: 0.15,
    VoiceEmotion.MYSTERIOUS: 0.6,
    VoiceEmotion.AUTHORITATIVE: 0.7,
    ...
}
```

---

### 4. aural-crate/ (6 files + Cargo.toml, 439 lines)

Minimal standalone Rust crate. Proof of concept that became the provider trait pattern.

**Source:** `aural/crates/aural/src/`

| File | Lines | Purpose |
|------|------:|---------|
| `lib.rs` | 15 | Module root |
| `provider.rs` | 45 | `Provider` trait: `id()`, `name()`, `models()`, `voices()`, `synthesize()`, `usage()` |
| `types.rs` | 140 | `Voice`, `VoiceSettings` (stability/similarity/style/speed), `OutputFormat` (10 variants with MIME), `Model`, `SynthesisRequest`, `UsageInfo` |
| `error.rs` | 40 | `Error` enum: Http, Api, RateLimited, Unauthorized, UnsupportedFormat |
| `providers/mod.rs` | 10 | Provider re-exports |
| `providers/elevenlabs.rs` | 190 | `ElevenLabs` struct — 4 models, config with base_url override |

**The seed types that propagated to all other versions:**

```rust
pub struct VoiceSettings {
    pub stability: f32,         // 0.0-1.0
    pub similarity_boost: f32,  // 0.0-1.0
    pub style: f32,             // 0.0-1.0
    pub use_speaker_boost: bool,
    pub speed: f32,             // default 1.0
}

pub enum OutputFormat {
    Mp3_44100_64, Mp3_44100_96, Mp3_44100_128, Mp3_44100_192,
    PcmS16Le_22050, PcmS16Le_44100, PcmMulaw_8000,
    OpusVbr_22050, OpusVbr_48000, Flac_44100,
}
```

---

### 5. rust-stub/ (8 files, 769 lines)

Early Tauri skeleton with 4 providers, no queue/cache/profiles.

**Source:** `TTTRPS-2/src-tauri/src/core/voice/`

| File | Lines | Purpose |
|------|------:|---------|
| `mod.rs` | 30 | Module root |
| `manager.rs` | 150 | `VoiceManager` — simple `HashMap<String, Box<dyn VoiceProvider>>` |
| `types.rs` | 180 | Basic types (subset of rust-full) |
| `providers/mod.rs` | 40 | Provider trait (same as aural but without `models()`) |
| `providers/elevenlabs.rs` | 140 | ElevenLabs (minimal) |
| `providers/fish_audio.rs` | 100 | Fish Audio (minimal) |
| `providers/ollama.rs` | 80 | Ollama (minimal) |
| `providers/openai.rs` | 90 | OpenAI (minimal) |

**Shows the transition from aural's types to the full system.** Manager is just a provider map, no orchestration.

---

### 6. rust-pre-queue/ (22 Rust + 3 Leptos files, 9,449 lines)

The system right before the queue was added. Includes the only Leptos voice UI found anywhere.

**Source:** `proxies/add-gemini/src-tauri/src/core/voice/` + `AI-RPG/remove-claude/frontend/src/components/voice/`

Same as rust-full minus:
- `queue/` directory (5 files) — no priority queue
- `download.rs` — no Piper voice downloader
- `install.rs` — no installation checker

Plus **Leptos UI components** (unique to this extraction):

| File | Lines | Purpose |
|------|------:|---------|
| `leptos-ui/settings_voice.rs` | 886 | Voice settings panel — provider selection, voice picker, test synthesis, volume/speed sliders |
| `leptos-ui/profile_manager.rs` | 672 | Voice profile CRUD — create/edit/delete profiles, link to NPCs, assign providers |
| `leptos-ui/voice_mod.rs` | 13 | Module root |

---

## Cross-Version Feature Matrix

| Feature | aural | rust-stub | python-mcp | rust-pre-queue | rust-full | rust-tui |
|---------|-------|-----------|------------|----------------|-----------|----------|
| **Providers** | 1 | 4 | 6 | 10 | 10 | 10 |
| **Cloud:** ElevenLabs | Y | Y | Y | Y | Y | Y |
| **Cloud:** OpenAI | - | Y | - | Y | Y | Y |
| **Cloud:** Fish Audio | - | Y | Y | Y | Y | Y |
| **Local:** Piper | - | - | Y | Y | Y | Y |
| **Local:** Ollama | - | Y | Y | Y | Y | Y |
| **Local:** Chatterbox | - | - | - | Y | Y | Y |
| **Local:** GPT-SoVits | - | - | - | Y | Y | Y |
| **Local:** XTTS v2 | - | - | - | Y | Y | Y |
| **Local:** Fish Speech | - | - | - | Y | Y | Y |
| **Local:** Dia | - | - | - | Y | Y | Y |
| **Local:** Coqui | - | - | Y | Y | Y | Y |
| **Queue** | - | - | asyncio | - | binary heap | binary heap + VecDeque |
| **Priority levels** | - | - | 4 | - | 5 | 5 |
| **Job retry** | - | - | - | - | Y | Y |
| **Cache** | - | - | disk+JSON | LRU+disk | LRU+disk | LRU+disk |
| **Profiles** | - | - | Y | Y | Y | Y |
| **Presets** | - | - | - | Y (13) | Y (13) | Y (13) |
| **Detection** | - | - | - | Y | Y | Y |
| **Download** | - | - | - | - | Y | Y |
| **Install checker** | - | - | - | - | Y | Y |
| **Emotion control** | - | - | Y (11) | - | - | - |
| **Streaming** | - | - | Y | - | - | - |
| **Health tracking** | - | - | Y | - | - | - |
| **Profile mapper** | - | - | Y | - | - | - |
| **MCP tools** | - | - | Y | - | - | - |
| **Leptos UI** | - | - | - | Y (1,571) | - | - |
| **Lines** | 439 | 769 | 4,300 | 9,449 | 8,030 | 8,642 |

## BONES Gap Analysis

| Feature | Available Across Codebases | BONES Status |
|---------|---------------------------|-------------|
| Provider trait + dispatch | All versions | **Protocol only** (`_draft.py`) |
| ElevenLabs provider | All versions | **Not implemented** |
| Multi-provider support (10 TTS engines) | rust-full, rust-tui | **Not implemented** |
| Priority queue with retry | rust-full, rust-tui, python-mcp | **Not implemented** |
| Audio cache (LRU, tagged) | rust-full, rust-tui, python-mcp | **Not implemented** |
| Voice profiles + NPC linking | rust-full, rust-tui, python-mcp | **Not implemented** |
| DM persona presets | rust-full, rust-tui | **Not implemented** |
| Emotion control (11 emotions) | python-mcp only | **Not implemented** |
| Streaming synthesis | python-mcp only | **Not implemented** |
| Voice profile mapper (personality -> voice params) | python-mcp only | **Not implemented** |
| Provider health tracking | python-mcp only | **Not implemented** |
| Local provider detection | rust-full, rust-tui, rust-pre-queue | **Not implemented** |
| Piper voice download (Hugging Face) | rust-full, rust-tui | **Not implemented** |
| Provider installation checker | rust-full, rust-tui | **Not implemented** |

**Recommended implementation path for BONES:**
1. Start with `aural-crate` types (439 lines) — proven `Provider` trait, `VoiceSettings`, `OutputFormat`
2. Add ElevenLabs + Ollama providers from `python-mcp` (cleaner async Python, matches BONES stack)
3. Port emotion control + voice profile mapper from `python-mcp` (unique, not in Rust versions)
4. Add disk cache from `python-mcp` `AudioCacheManager` pattern
5. Priority queue can come later — direct synthesis is fine for v1

## File Count Summary

| Subdir | Files | Lines | Stage |
|--------|------:|------:|-------|
| `aural-crate/` | 7 | 439 | Standalone proof of concept |
| `rust-stub/` | 8 | 769 | Early Tauri skeleton |
| `python-mcp/` | 11 | 4,300 | Python MCP with emotion + health + streaming |
| `rust-pre-queue/` | 25 | 9,449 | 10 providers + cache + profiles + Leptos UI |
| `rust-full/` | 26 | 8,030 | Full system with priority queue |
| `rust-tui/` | 27 | 8,642 | TUI port + alternative queue |
| **Total** | **104** | **31,629** | |
