//! Voice configuration service — credential keyring dance.
//!
//! Voice providers with API keys (ElevenLabs, FishAudio, OpenAI) need
//! a three-step credential dance:
//! 1. Store secret to keyring if new value provided (not masked)
//! 2. Restore from keyring if value is empty or masked ("********")
//! 3. Mask before persisting to config.toml

use crate::core::credentials::CredentialManager;
use crate::core::voice::types::VoiceConfig;

/// Mask value used to indicate a stored credential.
const CREDENTIAL_MASK: &str = "********";

/// Keyring service names for voice provider secrets.
fn voice_keyring_key(provider: &str) -> String {
    format!("voice_{}", provider)
}

/// Save voice config with credential dance: store secrets in keyring,
/// mask them in the config before persisting to disk.
///
/// Returns the masked config suitable for writing to config.toml.
pub fn prepare_voice_config_for_save(
    config: &mut VoiceConfig,
    credentials: &CredentialManager,
) -> Result<(), String> {
    // ElevenLabs
    if let Some(ref mut el) = config.elevenlabs {
        if !el.api_key.is_empty() && el.api_key != CREDENTIAL_MASK {
            credentials
                .store_provider_secret(&voice_keyring_key("elevenlabs"), &el.api_key)
                .map_err(|e| format!("Failed to store ElevenLabs key: {e}"))?;
        }
        el.api_key = CREDENTIAL_MASK.to_string();
    }

    // Fish Audio
    if let Some(ref mut fa) = config.fish_audio {
        if !fa.api_key.is_empty() && fa.api_key != CREDENTIAL_MASK {
            credentials
                .store_provider_secret(&voice_keyring_key("fish_audio"), &fa.api_key)
                .map_err(|e| format!("Failed to store Fish Audio key: {e}"))?;
        }
        fa.api_key = CREDENTIAL_MASK.to_string();
    }

    // OpenAI TTS
    if let Some(ref mut oai) = config.openai {
        if !oai.api_key.is_empty() && oai.api_key != CREDENTIAL_MASK {
            credentials
                .store_provider_secret(&voice_keyring_key("openai_tts"), &oai.api_key)
                .map_err(|e| format!("Failed to store OpenAI TTS key: {e}"))?;
        }
        oai.api_key = CREDENTIAL_MASK.to_string();
    }

    Ok(())
}

/// Restore voice config secrets from keyring. Called at startup after
/// loading config.toml (which contains masked values).
pub fn restore_voice_config_secrets(
    config: &mut VoiceConfig,
    credentials: &CredentialManager,
) {
    // ElevenLabs
    if let Some(ref mut el) = config.elevenlabs {
        if el.api_key.is_empty() || el.api_key == CREDENTIAL_MASK {
            if let Ok(key) = credentials.get_provider_secret(&voice_keyring_key("elevenlabs")) {
                el.api_key = key;
            }
        }
    }

    // Fish Audio
    if let Some(ref mut fa) = config.fish_audio {
        if fa.api_key.is_empty() || fa.api_key == CREDENTIAL_MASK {
            if let Ok(key) = credentials.get_provider_secret(&voice_keyring_key("fish_audio")) {
                fa.api_key = key;
            }
        }
    }

    // OpenAI TTS
    if let Some(ref mut oai) = config.openai {
        if oai.api_key.is_empty() || oai.api_key == CREDENTIAL_MASK {
            if let Ok(key) = credentials.get_provider_secret(&voice_keyring_key("openai_tts")) {
                oai.api_key = key;
            }
        }
    }
}
