//! The JSON the stable request context quotes.
//!
//! Upstream builds every structured fact with `JSON.stringify(value, replacer, 2)`,
//! where the replacer sorts each object's keys. That makes the quoted bytes a
//! function of the value alone, which is what a prompt identity needs. `Json`
//! keeps objects ordered as inserted, so the two writers can differ exactly the
//! way upstream does: pretty + sorted for prompt facts, compact + as-given for
//! the package-identity digest.

#[derive(Debug, Clone, PartialEq)]
#[expect(
    dead_code,
    reason = "the stable-context renderer only builds strings and objects; the rest are the JSON value shape a request-turn parser will need"
)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    /// Insertion-ordered `(key, value)` pairs.
    Object(Vec<(String, Json)>),
}

impl Json {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the renderer builds `Json::Object` directly; only the tests call this constructor"
        )
    )]
    pub fn object(entries: impl IntoIterator<Item = (impl Into<String>, Json)>) -> Json {
        Json::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        )
    }

    pub fn string(value: impl Into<String>) -> Json {
        Json::String(value.into())
    }
}

fn write_string(value: &str, out: &mut String) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            control if (control as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", control as u32));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

fn write_number(value: f64, out: &mut String) {
    if !value.is_finite() {
        out.push_str("null");
    } else if value.fract() == 0.0 && value.abs() < 1e21 {
        out.push_str(&format!("{}", value as i64));
    } else {
        out.push_str(&format!("{value}"));
    }
}

/// `JSON.stringify(value, null, 2)` with every object's keys sorted.
pub fn stable(value: &Json) -> String {
    let mut out = String::new();
    write_stable(value, 0, &mut out);
    out
}

fn write_stable(value: &Json, depth: usize, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Json::Number(number) => write_number(*number, out),
        Json::String(text) => write_string(text, out),
        Json::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                out.push('\n');
                out.push_str(&"  ".repeat(depth + 1));
                write_stable(item, depth + 1, out);
                if index + 1 < items.len() {
                    out.push(',');
                }
            }
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
            out.push(']');
        }
        Json::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            let mut sorted: Vec<&(String, Json)> = entries.iter().collect();
            sorted.sort_by(|(left, _), (right, _)| left.cmp(right));
            out.push('{');
            for (index, (key, item)) in sorted.iter().enumerate() {
                out.push('\n');
                out.push_str(&"  ".repeat(depth + 1));
                write_string(key, out);
                out.push_str(": ");
                write_stable(item, depth + 1, out);
                if index + 1 < sorted.len() {
                    out.push(',');
                }
            }
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
            out.push('}');
        }
    }
}

/// `JSON.stringify(value)`: compact, key order preserved.
#[allow(dead_code)]
pub fn compact(value: &Json) -> String {
    let mut out = String::new();
    write_compact(value, &mut out);
    out
}

fn write_compact(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Json::Number(number) => write_number(*number, out),
        Json::String(text) => write_string(text, out),
        Json::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_compact(item, out);
            }
            out.push(']');
        }
        Json::Object(entries) => {
            out.push('{');
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write_compact(item, out);
            }
            out.push('}');
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_keys_and_indents_by_two_spaces() {
        let value = Json::object([
            ("locale", Json::string("zh-CN")),
            ("selectedAgentId", Json::string("claude")),
            (
                "nested",
                Json::object([("b", Json::Number(1.0)), ("a", Json::Array(vec![]))]),
            ),
        ]);
        assert_eq!(
            stable(&value),
            "{\n  \"locale\": \"zh-CN\",\n  \"nested\": {\n    \"a\": [],\n    \"b\": 1\n  },\n  \"selectedAgentId\": \"claude\"\n}"
        );
    }

    #[test]
    fn keeps_insertion_order_when_compact() {
        let value = Json::object([("b", Json::Number(1.0)), ("a", Json::Number(2.0))]);
        assert_eq!(compact(&value), "{\"b\":1,\"a\":2}");
    }

    #[test]
    fn escapes_the_controls_javascript_escapes() {
        assert_eq!(
            stable(&Json::string("a\"b\\c\n\t\u{1}")),
            "\"a\\\"b\\\\c\\n\\t\\u0001\""
        );
    }
}
