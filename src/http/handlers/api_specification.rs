//! `/api/docs.json`: the v1 API's OpenAPI document.

use laravel::prelude::*;

use crate::http::handlers::api_docs::specification;
use crate::http::php_json;

/// Scramble's JSON response: pretty-printed, with PHP's escaped slashes and Unicode.
pub async fn show() -> Response {
    let body = php_json::escape(&php_json::pretty(&specification()));
    body.with_header("content-type", "application/json").into_response()
}
