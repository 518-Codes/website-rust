//! JSON encoded byte for byte as the PHP app's responses were, so API clients that compare or sign
//! response bodies see no change.

use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;
use serde_json::ser::{PrettyFormatter, Serializer};

/// A `200` JSON response encoded as Laravel's `response()->json()` does: PHP's `json_encode`
/// defaults, which escape `/` as `\/` and non-ASCII characters as `\uXXXX`.
pub struct PhpJson(pub Value);

impl IntoResponse for PhpJson {
    fn into_response(self) -> Response {
        let body = escape(&self.0.to_string());
        body.with_header("content-type", "application/json").into_response()
    }
}

/// A PHP float as `json_encode` writes it: whole numbers without a fraction (`-73`, not `-73.0`).
pub fn float(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e15 {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

/// `json_encode($value, JSON_PRETTY_PRINT)`'s layout: four-space indents and `": "`. Laravel uses it,
/// without escaping, for error responses, and Scramble with escaping for `/api/docs.json`.
pub fn pretty(value: &Value) -> String {
    let mut bytes = Vec::new();
    let mut serializer = Serializer::with_formatter(&mut bytes, PrettyFormatter::with_indent(b"    "));
    value.serialize(&mut serializer).expect("a JSON value serializes");
    String::from_utf8(bytes).expect("serde_json writes UTF-8")
}

/// Blade's `@json($value)`, which also encodes `<`, `>`, `&`, `'`, and `"` in strings as `\u..`
/// escapes, so the JSON is safe inside a `<script>`.
pub fn blade(value: &Value) -> String {
    let json = escape(&value.to_string());
    let mut encoded = String::with_capacity(json.len());
    let mut chars = json.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some('"') => encoded.push_str("\\u0022"),
                Some(next) => {
                    encoded.push('\\');
                    encoded.push(next);
                }
                None => encoded.push('\\'),
            },
            '<' => encoded.push_str("\\u003C"),
            '>' => encoded.push_str("\\u003E"),
            '&' => encoded.push_str("\\u0026"),
            '\'' => encoded.push_str("\\u0027"),
            ch => encoded.push(ch),
        }
    }
    encoded
}

/// Escapes encoded JSON as `json_encode` does without `JSON_UNESCAPED_SLASHES` and
/// `JSON_UNESCAPED_UNICODE`. Both characters only occur inside strings, so replacing them anywhere
/// is safe.
pub fn escape(json: &str) -> String {
    let mut escaped = String::with_capacity(json.len());
    for ch in json.chars() {
        match ch {
            '/' => escaped.push_str("\\/"),
            ch if ch.is_ascii() => escaped.push(ch),
            ch => {
                for unit in ch.encode_utf16(&mut [0; 2]) {
                    escaped.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Expected values from PHP 8.4's `json_encode`.
    #[test]
    fn it_encodes_like_php() {
        let value = json!({
            "url": "https://518.codes/a",
            "name": "Café — 🎉",
            "lat": float(42.6527),
            "lng": float(-73.0),
            "c": "\u{1f}\t",
        });

        assert_eq!(
            escape(&value.to_string()),
            r#"{"url":"https:\/\/518.codes\/a","name":"Caf\u00e9 \u2014 \ud83c\udf89","lat":42.6527,"lng":-73,"c":"\u001f\t"}"#
        );
        assert_eq!(pretty(&json!({"message": "a/b"})), "{\n    \"message\": \"a/b\"\n}");
        assert_eq!(
            blade(&json!({"text": "<b class=\"x\">Tom's & \\\"</b>"})),
            r#"{"text":"\u003Cb class=\u0022x\u0022\u003ETom\u0027s \u0026 \\\u0022\u003C\/b\u003E"}"#
        );
    }
}
