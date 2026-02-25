//! Service layer — domain orchestration between views and core modules.
//!
//! Views call services; services call core. This avoids duplicating
//! Tauri command-layer logic across consumers.

pub mod generation;
pub mod npc;
pub mod oauth;
pub mod voice;
