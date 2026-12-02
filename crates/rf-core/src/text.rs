//! Translatable engine messages.
//!
//! Status lines, step summaries and errors are stored (in `events.jsonl` and
//! `session.json`) as a template plus arguments rather than finished text, so
//! an interface can show them in whatever language it currently uses:
//!
//! ```text
//! \u{2}第 {} 轮审稿人建议接收\u{1f}2\u{3}
//! ```
//!
//! The template is the Chinese wording with `{}` slots; it doubles as the
//! lookup key for translations and as the fallback text. Arguments may contain
//! further messages (e.g. a translated label), and messages may be embedded in
//! longer strings such as error chains. Plain strings without markers render
//! unchanged, so older sessions keep working.

use std::fmt::Display;

const OPEN: char = '\u{2}';
const SEP: char = '\u{1f}';
const CLOSE: char = '\u{3}';

/// Encode a message: `template` with `{}` slots filled by `args` at render time.
pub fn msg(template: &str, args: &[&dyn Display]) -> String {
    let mut s = String::new();
    s.push(OPEN);
    s.push_str(template);
    for a in args {
        s.push(SEP);
        s.push_str(&a.to_string());
    }
    s.push(CLOSE);
    s
}

/// Render every message in `s`; `translate` maps a template to its
/// translation (`None` keeps the Chinese template).
pub fn render(s: &str, translate: &dyn Fn(&str) -> Option<String>) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = String::new();
    while i < chars.len() {
        if chars[i] == OPEN {
            let (text, next) = segment(&chars, i + 1, translate);
            out.push_str(&text);
            i = next;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// Render with the Chinese templates (command-line output, prompts).
pub fn plain(s: &str) -> String {
    render(s, &|_| None)
}

/// Parse one message starting after its OPEN marker; returns the rendered text
/// and the index after its CLOSE marker.
fn segment(chars: &[char], mut i: usize, translate: &dyn Fn(&str) -> Option<String>) -> (String, usize) {
    let mut fields: Vec<String> = vec![String::new()];
    while i < chars.len() {
        match chars[i] {
            OPEN => {
                let (text, next) = segment(chars, i + 1, translate);
                fields.last_mut().unwrap().push_str(&text);
                i = next;
                continue;
            }
            SEP => fields.push(String::new()),
            CLOSE => {
                i += 1;
                break;
            }
            c => fields.last_mut().unwrap().push(c),
        }
        i += 1;
    }
    let template = fields.remove(0);
    let pattern = translate(&template).unwrap_or(template);
    let mut out = String::new();
    let mut args = fields.into_iter();
    let mut parts = pattern.split("{}");
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for part in parts {
        out.push_str(&args.next().unwrap_or_default());
        out.push_str(part);
    }
    (out, i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_and_embedded() {
        let label = msg("拒稿", &[]);
        let m = msg("{} · 未解决 major {} / 共 {} 条", &[&label, &5, &10]);
        assert_eq!(plain(&m), "拒稿 · 未解决 major 5 / 共 10 条");
        let en = |t: &str| match t {
            "拒稿" => Some("Reject".to_string()),
            "{} · 未解决 major {} / 共 {} 条" => Some("{} · {} open major / {} total".to_string()),
            _ => None,
        };
        assert_eq!(render(&m, &en), "Reject · 5 open major / 10 total");
        // Embedded in an error chain, and plain text untouched.
        let chain = format!("context: {}", msg("运行{}", &[&msg("超时", &[])]));
        assert_eq!(plain(&chain), "context: 运行超时");
        assert_eq!(plain("no markers"), "no markers");
    }
}
