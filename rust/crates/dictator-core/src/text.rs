/// Split a message into chunks no longer than `max_chars` Unicode scalar
/// values. Prefers paragraph/newline/space boundaries when they are not too
/// far back, so code blocks and sentences are less likely to be torn apart.
pub fn split_message(text: &str, max_chars: usize) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let max_chars = max_chars.max(1);
    let mut out = Vec::new();
    let mut rest = text;

    while !rest.is_empty() {
        if rest.chars().count() <= max_chars {
            out.push(rest.to_string());
            break;
        }
        let end = rest
            .char_indices()
            .nth(max_chars)
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let prefix = &rest[..end];

        let newline = prefix.rfind('\n').map(|i| i + 1);
        let whitespace = prefix
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map(|(i, c)| i + c.len_utf8());

        let candidate = newline.or(whitespace).filter(|&i| i >= end / 2);
        let split_at = candidate.unwrap_or(end);

        let (head, tail) = rest.split_at(split_at);
        if head.is_empty() {
            // Defensive: should never happen because split_at >= end/2 >= 1.
            let (head, tail) = rest.split_at(end);
            out.push(head.to_string());
            rest = tail;
        } else {
            out.push(head.to_string());
            rest = tail;
        }
    }
    out
}

/// Truncate a string to at most `max_bytes` bytes on a UTF-8 boundary, adding
/// a visible marker when content was removed.
pub fn truncate_bytes(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = s[..end].to_string();
    out.push_str("\n…[truncated]");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_message_is_single_chunk() {
        assert_eq!(split_message("hello", 4096), vec!["hello"]);
        assert!(split_message("", 4096).is_empty());
    }

    #[test]
    fn respects_unicode_limit() {
        let text = "😀".repeat(30);
        let chunks = split_message(&text, 10);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.chars().count() <= 10));
        assert_eq!(chunks.concat(), text);
    }

    #[test]
    fn prefers_newline_and_preserves_content() {
        let text = "first line\nsecond line\nthird line";
        let chunks = split_message(text, 15);
        assert!(chunks.len() >= 2);
        assert_eq!(chunks.concat(), text);
        assert!(chunks.iter().all(|c| c.chars().count() <= 15));
        assert!(chunks[0].ends_with('\n'));
    }

    #[test]
    fn truncate_utf8() {
        let s = "abcdef";
        assert_eq!(truncate_bytes(s, 3), "abc\n…[truncated]");
        let u = "привет";
        let t = truncate_bytes(u, 5);
        assert!(t.starts_with("пр"));
        assert!(t.ends_with("…[truncated]"));
    }
}
