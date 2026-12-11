/// Escape XML text content.
#[must_use]
pub fn escape_xml(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// Make `text` safe to place inside an XML comment.
pub(crate) fn comment_text(text: &str) -> String {
    let mut cleaned = text.replace(['\r', '\n'], " ");
    while cleaned.contains("--") {
        cleaned = cleaned.replace("--", "-");
    }
    if cleaned.ends_with('-') {
        cleaned.push(' ');
    }
    cleaned
}
