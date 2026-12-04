//! `/api/docs` and `/api/docs.json`: the v1 API's OpenAPI document and its Scalar reference page,
//! which the PHP app generated with Scramble. Both are public but unlisted: no page links to them,
//! and the page asks search engines not to index it.
//!
//! `resources/api/openapi.json` is Scramble's document for the PHP app (`php artisan
//! scramble:export`), with the server URL filled in per request. Update it with the API.

use std::sync::LazyLock;

use laravel::prelude::*;
use laravel::url;
use laravel::view::View;
use serde_json::{Value, json};

use crate::http::php_json;

static SPECIFICATION: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../resources/api/openapi.json")).expect("the OpenAPI document is JSON")
});

/// The Scalar API reference, styled like the site's terminal.
pub async fn show() -> View {
    view("api_docs", data! { spec => php_json::blade(&specification()) })
}

/// The document, with the API's URL on this host as its server.
pub fn specification() -> Value {
    let mut specification = SPECIFICATION.clone();
    specification["servers"] = json!([{ "url": url::to("/api/v1") }]);
    specification
}
