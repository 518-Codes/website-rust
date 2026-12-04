//! The query parameters of the v1 list endpoints, validated with the PHP app's rules and messages.
//!
//! PHP answers a bad `filter`, `search`, or `per_page` with a `422`, where `Query<T>` would drop
//! the value, so these follow Laravel's `sometimes|integer|min:1`, `sometimes|in:upcoming,past`,
//! and `sometimes|string|max:255` rules exactly, including which values they accept.

use std::collections::HashMap;

use laravel::prelude::*;
use laravel::validation::InvalidInput;

/// The default page size, and the most a client may ask for.
const PER_PAGE: u64 = 20;
const MAX_PER_PAGE: u64 = 100;

/// A query string as PHP reads it after `TrimStrings` and `ConvertEmptyStringsToNull`.
pub struct Listing {
    params: HashMap<String, Param>,
    errors: InvalidInput,
}

enum Param {
    Text(String),
    Null,
    /// `name[]=..`, which no rule here accepts.
    Array,
}

impl Listing {
    pub fn new(request: &Request) -> Self {
        let query = request.uri().query().unwrap_or_default();
        let mut params = HashMap::new();
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            let (name, param) = match key.split_once('[') {
                Some((name, _)) => (name.to_owned(), Param::Array),
                None => (key.into_owned(), text(&value)),
            };
            params.insert(name, param);
        }

        Self {
            params,
            errors: InvalidInput::new(),
        }
    }

    /// `filter`: `upcoming` (the default) or `past`.
    pub fn is_past(&mut self) -> bool {
        match self.params.get("filter") {
            None => false,
            Some(Param::Text(filter)) if filter == "upcoming" => false,
            Some(Param::Text(filter)) if filter == "past" => true,
            Some(_) => {
                self.errors.add("filter", "The selected filter is invalid.");
                false
            }
        }
    }

    /// `search`: text to find in members' names. PHP skips the filter for `"0"`, which it treats
    /// as false.
    pub fn search(&mut self) -> Option<String> {
        match self.params.get("search") {
            None => None,
            Some(Param::Text(search)) if search.chars().count() > 255 => {
                self.errors
                    .add("search", "The search field must not be greater than 255 characters.");
                None
            }
            Some(Param::Text(search)) => Some(search.clone()).filter(|search| search != "0"),
            Some(_) => {
                self.errors.add("search", "The search field must be a string.");
                None
            }
        }
    }

    /// `per_page`: at least 1, and at most 100 however many the client asks for.
    pub fn per_page(&mut self) -> u64 {
        let (integer, at_least_one) = match self.params.get("per_page") {
            None => return PER_PAGE,
            Some(Param::Text(value)) => (php_integer(value), is_at_least_one(value)),
            Some(Param::Null) => (None, false),
            Some(Param::Array) => (None, true),
        };
        if integer.is_none() {
            self.errors.add("per_page", "The per page field must be an integer.");
        }
        if !at_least_one {
            self.errors.add("per_page", "The per page field must be at least 1.");
        }

        integer.map_or(PER_PAGE, |per_page| per_page.clamp(1, MAX_PER_PAGE as i64) as u64)
    }

    /// The parameters' errors, as a `422`, if any failed.
    pub fn validate(self) -> laravel::Result<()> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.into())
        }
    }
}

fn text(value: &str) -> Param {
    let trimmed =
        value.trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, '\u{FEFF}' | '\u{200B}' | '\u{200E}'));
    if trimmed.is_empty() {
        Param::Null
    } else {
        Param::Text(trimmed.to_owned())
    }
}

/// PHP's `filter_var($value, FILTER_VALIDATE_INT)`: an optional sign, then `0` or digits without a
/// leading zero, within a 64-bit integer.
fn php_integer(value: &str) -> Option<i64> {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    let canonical = digits == "0" || (!digits.starts_with('0') && !digits.is_empty());
    if !canonical || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.strip_prefix('+').unwrap_or(value).parse().ok()
}

/// Laravel's `min:1` for a field with the `integer` rule: a numeric value must be at least 1, and
/// any other text at least one character long.
fn is_at_least_one(value: &str) -> bool {
    match is_numeric(value).then(|| value.parse::<f64>()) {
        Some(Ok(number)) => number >= 1.0,
        _ => !value.is_empty(),
    }
}

/// PHP's `is_numeric` for trimmed text: decimal digits with an optional sign, fraction, and
/// exponent.
fn is_numeric(value: &str) -> bool {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let mantissa_ok = digits(whole) && digits(fraction) && !(whole.is_empty() && fraction.is_empty());
    let exponent_ok = exponent.is_none_or(|exponent| {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        !exponent.is_empty() && digits(exponent)
    });
    mantissa_ok && exponent_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected values from PHP 8.4's `filter_var(.., FILTER_VALIDATE_INT)` and `is_numeric`.
    #[test]
    fn it_reads_numbers_as_php_does() {
        let integers = [
            ("5", Some(5)),
            ("+5", Some(5)),
            ("-3", Some(-3)),
            ("0", Some(0)),
            ("-0", Some(0)),
            ("05", None),
            ("1.5", None),
            ("5e1", None),
            ("0x1A", None),
            ("abc", None),
            ("99999999999999999999", None),
        ];
        for (value, expected) in integers {
            assert_eq!(php_integer(value), expected, "{value}");
        }

        let numeric = [
            ("1.5", true),
            (".5", true),
            ("5.", true),
            ("5e1", true),
            ("-2E-3", true),
            ("0x1A", false),
            ("e5", false),
            (".", false),
            ("inf", false),
            ("1e", false),
        ];
        for (value, expected) in numeric {
            assert_eq!(is_numeric(value), expected, "{value}");
        }
    }
}
