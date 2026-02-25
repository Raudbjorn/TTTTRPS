//! NPC conversation services — per-NPC chat lock and orchestration.

use std::collections::HashMap;
use std::sync::Arc;

use once_cell::sync::Lazy;
use tokio::sync::Mutex;

/// Per-NPC chat locks prevent race conditions when multiple concurrent
/// messages are sent to the same NPC (e.g., rapid Enter presses).
///
/// Each NPC gets its own `Mutex<()>` keyed by NPC ID. The lock is held
/// for the duration of a streaming LLM response, ensuring messages are
/// processed sequentially per-NPC while allowing parallel conversations
/// with different NPCs.
static NPC_CHAT_LOCKS: Lazy<Mutex<HashMap<String, Arc<Mutex<()>>>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

/// Acquire or create a per-NPC chat lock.
///
/// Returns an `Arc<Mutex<()>>` that can be locked inside a spawned task.
/// The caller should use `lock.lock_owned().await` to get an `OwnedMutexGuard`
/// that is `Send` and can be held across `.await` points.
pub async fn get_npc_lock(npc_id: &str) -> Arc<Mutex<()>> {
    let mut locks = NPC_CHAT_LOCKS.lock().await;
    locks
        .entry(npc_id.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_npc_lock_same_id_returns_same_arc() {
        let lock1 = get_npc_lock("npc-123").await;
        let lock2 = get_npc_lock("npc-123").await;
        assert!(Arc::ptr_eq(&lock1, &lock2));
    }

    #[tokio::test]
    async fn test_npc_lock_different_ids_independent() {
        let lock1 = get_npc_lock("npc-a").await;
        let lock2 = get_npc_lock("npc-b").await;
        assert!(!Arc::ptr_eq(&lock1, &lock2));
    }
}
