//! Generation services — dual-path location/NPC generation.
//!
//! Tries AI (LLM) generation first; falls back to procedural templates
//! if no LLM is configured or if the LLM call fails.

use crate::core::location_gen::{Location, LocationGenerationOptions, LocationGenerator};

/// Generate a location using the best available method.
///
/// Strategy:
/// 1. If the generator has an LLM client, try `generate_detailed()` (AI-enhanced)
/// 2. If LLM is unavailable or fails, fall back to `generate_quick()` (template-based)
///
/// This ensures the user always gets a result, even without an LLM provider configured.
pub async fn generate_location(
    generator: &LocationGenerator,
    options: &LocationGenerationOptions,
) -> Location {
    // Try AI-enhanced generation first
    match generator.generate_detailed(options).await {
        Ok(location) => {
            log::info!("Location generated via LLM: {}", location.name);
            location
        }
        Err(e) => {
            log::debug!("LLM location generation failed (using template fallback): {e}");
            let location = generator.generate_quick(options);
            log::info!("Location generated via template: {}", location.name);
            location
        }
    }
}
