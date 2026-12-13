use async_trait::async_trait;
use reqwest::Client;
use serde_json::json;
use tracing::debug;

use crate::error::{Error, Result};
use crate::provider::Provider;
use crate::types::{Model, OutputFormat, SynthesisRequest, UsageInfo, Voice};

const BASE_URL: &str = "https://api.elevenlabs.io/v1";
const DEFAULT_MODEL: &str = "eleven_multilingual_v2";

#[derive(Debug, Clone)]
pub struct Config {
    pub api_key: String,
    pub model_id: Option<String>,
    /// Override the API base URL (useful for regional endpoints or proxies).
    pub base_url: Option<String>,
}

pub struct ElevenLabs {
    client: Client,
    config: Config,
}

impl ElevenLabs {
    pub fn new(config: Config) -> Self {
        Self {
            client: Client::new(),
            config,
        }
    }

    fn base_url(&self) -> &str {
        self.config.base_url.as_deref().unwrap_or(BASE_URL)
    }

    fn format_param(format: &OutputFormat) -> &'static str {
        match format {
            OutputFormat::Mp3_44100_128 => "mp3_44100_128",
            OutputFormat::Mp3_44100_192 => "mp3_44100_192",
            OutputFormat::Mp3_44100_64 => "mp3_44100_64",
            OutputFormat::Mp3_22050_32 => "mp3_22050_32",
            OutputFormat::Pcm16000 => "pcm_16000",
            OutputFormat::Pcm22050 => "pcm_22050",
            OutputFormat::Pcm24000 => "pcm_24000",
            OutputFormat::Pcm44100 => "pcm_44100",
            OutputFormat::Opus48000_64 => "opus_48000_64",
            OutputFormat::Opus48000_128 => "opus_48000_128",
        }
    }
}

#[async_trait]
impl Provider for ElevenLabs {
    fn id(&self) -> &str {
        "elevenlabs"
    }

    fn name(&self) -> &str {
        "ElevenLabs"
    }

    fn models(&self) -> Vec<Model> {
        vec![
            Model {
                id: "eleven_v3".into(),
                name: "Eleven v3".into(),
                description: Some(
                    "Latest model — emotional range, natural delivery, 70+ languages".into(),
                ),
                max_characters: Some(5_000),
                languages: vec!["70+ languages".into()],
            },
            Model {
                id: "eleven_multilingual_v2".into(),
                name: "Multilingual v2".into(),
                description: Some("High-quality, consistent delivery across 29 languages".into()),
                max_characters: Some(10_000),
                languages: vec!["29 languages".into()],
            },
            Model {
                id: "eleven_flash_v2_5".into(),
                name: "Flash v2.5".into(),
                description: Some("Lowest latency (~75ms), ideal for real-time use".into()),
                max_characters: Some(40_000),
                languages: vec!["32 languages".into()],
            },
            Model {
                id: "eleven_turbo_v2_5".into(),
                name: "Turbo v2.5".into(),
                description: Some("Low-latency model for 32 languages".into()),
                max_characters: Some(40_000),
                languages: vec!["32 languages".into()],
            },
        ]
    }

    async fn voices(&self) -> Result<Vec<Voice>> {
        let url = format!("{}/voices", self.base_url());
        debug!(url, "fetching voices");

        let response = self
            .client
            .get(&url)
            .header("xi-api-key", &self.config.api_key)
            .send()
            .await?;

        if response.status() == 401 {
            return Err(Error::Unauthorized);
        }

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let message = response.text().await.unwrap_or_default();
            return Err(Error::Api { status, message });
        }

        let data: serde_json::Value = response.json().await?;

        let voices = data["voices"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| {
                        Some(Voice {
                            id: v["voice_id"].as_str()?.to_string(),
                            name: v["name"].as_str()?.to_string(),
                            provider: "elevenlabs".into(),
                            description: v["description"].as_str().map(String::from),
                            preview_url: v["preview_url"].as_str().map(String::from),
                            category: v["category"].as_str().map(String::from),
                            labels: v["labels"]
                                .as_object()
                                .map(|obj| {
                                    obj.iter()
                                        .map(|(k, v)| {
                                            format!("{}: {}", k, v.as_str().unwrap_or_default())
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(voices)
    }

    async fn synthesize(&self, request: &SynthesisRequest) -> Result<Vec<u8>> {
        let model_id = request
            .model_id
            .as_deref()
            .or(self.config.model_id.as_deref())
            .unwrap_or(DEFAULT_MODEL);

        let format_str = Self::format_param(&request.output_format);
        let url = format!(
            "{}/text-to-speech/{}?output_format={}",
            self.base_url(),
            request.voice_id,
            format_str,
        );

        let settings = request.settings.clone().unwrap_or_default();

        let body = json!({
            "text": request.text,
            "model_id": model_id,
            "voice_settings": {
                "stability": settings.stability,
                "similarity_boost": settings.similarity_boost,
                "style": settings.style,
                "use_speaker_boost": settings.use_speaker_boost,
                "speed": settings.speed,
            }
        });

        debug!(model_id, voice_id = %request.voice_id, "synthesizing");

        let response = self
            .client
            .post(&url)
            .header("xi-api-key", &self.config.api_key)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await?;

        match response.status().as_u16() {
            401 => return Err(Error::Unauthorized),
            429 => return Err(Error::RateLimited),
            s if s >= 400 => {
                let message = response.text().await.unwrap_or_default();
                return Err(Error::Api { status: s, message });
            }
            _ => {}
        }

        Ok(response.bytes().await?.to_vec())
    }

    async fn usage(&self) -> Result<Option<UsageInfo>> {
        let url = format!("{}/user/subscription", self.base_url());

        let response = self
            .client
            .get(&url)
            .header("xi-api-key", &self.config.api_key)
            .send()
            .await?;

        if response.status() == 401 {
            return Err(Error::Unauthorized);
        }

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let message = response.text().await.unwrap_or_default();
            return Err(Error::Api { status, message });
        }

        let data: serde_json::Value = response.json().await?;

        Ok(Some(UsageInfo {
            characters_used: data["character_count"].as_u64().unwrap_or(0),
            characters_limit: data["character_limit"].as_u64().unwrap_or(0),
            tier: data["tier"].as_str().map(String::from),
            next_reset_unix: data["next_character_count_reset_unix"].as_i64(),
        }))
    }
}
