use serde::{Deserialize, Serialize};

/// A voice available from a TTS provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub description: Option<String>,
    pub preview_url: Option<String>,
    pub category: Option<String>,
    pub labels: Vec<String>,
}

/// Per-voice synthesis tuning knobs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSettings {
    pub stability: f32,
    pub similarity_boost: f32,
    #[serde(default)]
    pub style: f32,
    #[serde(default)]
    pub use_speaker_boost: bool,
    #[serde(default = "default_speed")]
    pub speed: f32,
}

fn default_speed() -> f32 {
    1.0
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            stability: 0.5,
            similarity_boost: 0.75,
            style: 0.0,
            use_speaker_boost: false,
            speed: 1.0,
        }
    }
}

/// Audio output format for synthesis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OutputFormat {
    #[default]
    Mp3_44100_128,
    Mp3_44100_192,
    Mp3_44100_64,
    Mp3_22050_32,
    Pcm16000,
    Pcm22050,
    Pcm24000,
    Pcm44100,
    Opus48000_64,
    Opus48000_128,
}

impl OutputFormat {
    pub const ALL: &[OutputFormat] = &[
        Self::Mp3_44100_128,
        Self::Mp3_44100_192,
        Self::Mp3_44100_64,
        Self::Mp3_22050_32,
        Self::Pcm16000,
        Self::Pcm22050,
        Self::Pcm24000,
        Self::Pcm44100,
        Self::Opus48000_64,
        Self::Opus48000_128,
    ];

    #[must_use]
    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Mp3_44100_128 | Self::Mp3_44100_192 | Self::Mp3_44100_64 | Self::Mp3_22050_32 => {
                "audio/mpeg"
            }
            Self::Pcm16000 | Self::Pcm22050 | Self::Pcm24000 | Self::Pcm44100 => "audio/pcm",
            Self::Opus48000_64 | Self::Opus48000_128 => "audio/opus",
        }
    }

    #[must_use]
    pub fn file_extension(&self) -> &'static str {
        match self {
            Self::Mp3_44100_128 | Self::Mp3_44100_192 | Self::Mp3_44100_64 | Self::Mp3_22050_32 => {
                "mp3"
            }
            Self::Pcm16000 | Self::Pcm22050 | Self::Pcm24000 | Self::Pcm44100 => "pcm",
            Self::Opus48000_64 | Self::Opus48000_128 => "opus",
        }
    }
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Mp3_44100_128 => write!(f, "MP3 44.1kHz 128kbps"),
            Self::Mp3_44100_192 => write!(f, "MP3 44.1kHz 192kbps"),
            Self::Mp3_44100_64 => write!(f, "MP3 44.1kHz 64kbps"),
            Self::Mp3_22050_32 => write!(f, "MP3 22.05kHz 32kbps"),
            Self::Pcm16000 => write!(f, "PCM 16kHz"),
            Self::Pcm22050 => write!(f, "PCM 22.05kHz"),
            Self::Pcm24000 => write!(f, "PCM 24kHz"),
            Self::Pcm44100 => write!(f, "PCM 44.1kHz"),
            Self::Opus48000_64 => write!(f, "Opus 48kHz 64kbps"),
            Self::Opus48000_128 => write!(f, "Opus 48kHz 128kbps"),
        }
    }
}

/// A TTS model offered by a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub max_characters: Option<u32>,
    pub languages: Vec<String>,
}

/// Request to synthesize text into speech.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SynthesisRequest {
    pub text: String,
    pub voice_id: String,
    pub model_id: Option<String>,
    pub output_format: OutputFormat,
    pub settings: Option<VoiceSettings>,
}

/// Subscription / quota information from a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageInfo {
    pub characters_used: u64,
    pub characters_limit: u64,
    pub tier: Option<String>,
    pub next_reset_unix: Option<i64>,
}
