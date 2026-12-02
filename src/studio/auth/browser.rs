pub use crate::common::core::browser::open_browser;
pub fn parse_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let mut iter = pair.splitn(2, '=');
        let k = iter.next()?;
        let v = iter.next().unwrap_or("");
        if k == key {
            return Some(url_decode(v));
        }
    }
    None
}
fn url_decode(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let h1 = chars.next().unwrap_or('0');
            let h2 = chars.next().unwrap_or('0');
            let hex = format!("{h1}{h2}");
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                out.push(byte as char);
            } else {
                out.push('%');
                out.push(h1);
                out.push(h2);
            }
        } else if c == '+' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}
pub fn try_extract_code_from_args() -> Option<(String, String)> {
    for arg in std::env::args().skip(1) {
        let lower = arg.to_lowercase();
        if lower.starts_with("vertexia-studio://") || lower.starts_with("vertexia://") {
            if let Some(q) = arg.split('?').nth(1) {
                let code = parse_query_param(q, "code");
                let state = parse_query_param(q, "state").unwrap_or_default();
                if let Some(c) = code {
                    if !c.is_empty() {
                        return Some((c, state));
                    }
                }
            }
        }
        if arg.contains("code=") && (arg.starts_with("http://") || arg.starts_with("vertexia")) {
            if let Some(q) = arg.split('?').nth(1) {
                if let Some(c) = parse_query_param(q, "code") {
                    let state = parse_query_param(q, "state").unwrap_or_default();
                    if !c.is_empty() {
                        return Some((c, state));
                    }
                }
            }
        }
    }
    None
}
pub fn try_extract_edit_target_from_args() -> Option<(i32, String)> {
    for arg in std::env::args().skip(1) {
        let lower = arg.to_lowercase();
        if lower.starts_with("vertexia-studio://") || lower.starts_with("vertexia://") {
            let Some(q) = arg.split('?').nth(1) else {
                continue;
            };
            let game_raw = parse_query_param(q, "game").or_else(|| parse_query_param(q, "game_id"))?;
            let game_id: i32 = game_raw.trim().parse().ok()?;
            if game_id <= 0 {
                continue;
            }
            let base = parse_query_param(q, "base")
                .or_else(|| parse_query_param(q, "api"))
                .unwrap_or_default();
            return Some((game_id, base.trim().trim_end_matches('/').to_string()));
        }
    }
    None
}
pub fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '~' {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
