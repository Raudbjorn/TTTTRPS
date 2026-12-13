//! OAuth service helpers — token refresh, error classification.

/// Classify a Copilot device-flow error into a user-friendly message.
///
/// The raw error strings from the device flow are technical and unhelpful.
/// This maps them to actionable messages.
pub fn classify_copilot_error(error: &str) -> &str {
    let lower = error.to_lowercase();

    if lower.contains("device code expired") || lower.contains("expired_token") {
        "Device code expired — please restart the authorization flow"
    } else if lower.contains("authorization denied")
        || lower.contains("access_denied")
        || lower.contains("authorization_declined")
    {
        "Authorization was denied — check your GitHub Copilot subscription"
    } else if lower.contains("not found")
        || lower.contains("404")
        || lower.contains("no copilot")
    {
        "GitHub Copilot not available for this account"
    } else if lower.contains("network")
        || lower.contains("connection")
        || lower.contains("timeout")
        || lower.contains("dns")
    {
        "Network error — check your internet connection and try again"
    } else if lower.contains("rate limit") || lower.contains("429") {
        "Rate limited — wait a moment and try again"
    } else {
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_expired() {
        let msg = classify_copilot_error("Device code expired after 900s");
        assert!(msg.contains("expired"));
        assert!(msg.contains("restart"));
    }

    #[test]
    fn test_classify_denied() {
        let msg = classify_copilot_error("authorization denied by user");
        assert!(msg.contains("denied"));
    }

    #[test]
    fn test_classify_network() {
        let msg = classify_copilot_error("connection timeout after 30s");
        assert!(msg.contains("Network"));
    }

    #[test]
    fn test_classify_unknown_passthrough() {
        let raw = "some totally unknown error";
        let msg = classify_copilot_error(raw);
        assert_eq!(msg, raw);
    }
}
