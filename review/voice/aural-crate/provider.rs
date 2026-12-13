use async_trait::async_trait;

use crate::error::Result;
use crate::types::{Model, SynthesisRequest, UsageInfo, Voice};

/// Trait implemented by each TTS backend (ElevenLabs, Azure, Google, etc.).
#[async_trait]
pub trait Provider: Send + Sync {
    /// Short unique identifier, e.g. `"elevenlabs"`.
    fn id(&self) -> &str;

    /// Human-readable name, e.g. `"ElevenLabs"`.
    fn name(&self) -> &str;

    /// Models this provider exposes.
    fn models(&self) -> Vec<Model>;

    /// Fetch available voices from the provider.
    async fn voices(&self) -> Result<Vec<Voice>>;

    /// Synthesize text and return raw audio bytes.
    async fn synthesize(&self, request: &SynthesisRequest) -> Result<Vec<u8>>;

    /// Query subscription / character usage. Returns `None` if the provider
    /// does not expose usage info.
    async fn usage(&self) -> Result<Option<UsageInfo>> {
        Ok(None)
    }
}
