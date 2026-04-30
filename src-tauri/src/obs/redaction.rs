/// Truncate and cap content for crash-like reports (no chat/memory data should be passed in).
pub fn redact_for_crash(raw: &str) -> String {
    let trimmed = raw.trim();
    let max = 800usize;
    if trimmed.chars().count() <= max {
        return trimmed.to_string();
    }
    trimmed.chars().take(max).collect::<String>() + "…[truncated]"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_long_string() {
        let s = "a".repeat(2000);
        let o = redact_for_crash(&s);
        assert!(o.len() < s.len());
        assert!(o.ends_with("…[truncated]"));
    }
}
