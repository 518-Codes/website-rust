//! Error responses under `/api/` in the PHP app's format, so API clients see the same bodies.
//!
//! Laravel renders an HTTP exception there as `{"message": ..}`, pretty-printed, with the
//! exception's own message: empty for `abort(404)`, and "Too Many Attempts." for a rate limit. The
//! handlers raise a missing model's message themselves (see `not_found`). Validation errors and
//! `401 Unauthenticated.` already match it, and server errors keep the framework's rendering.

use laravel::http::StatusCode;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::http::php_json;

pub fn respond(response: Response, error: &laravel::Error, request: &Request) -> Response {
    let status = response.status();
    let is_php_http_exception =
        status.is_client_error() && status != StatusCode::UNAUTHORIZED && !error.is::<InvalidInput>();
    if !request.path().starts_with("/api/") || !is_php_http_exception {
        return response;
    }

    let mut php = php_response(status, &error.to_string());
    for (name, value) in response.headers() {
        if name != "content-length" && name != "content-type" {
            php.headers_mut().insert(name.clone(), value.clone());
        }
    }
    php
}

/// Symfony's message for a `405`, which the router answers before any route middleware runs, so
/// this global middleware rewrites it with the methods the router put in `Allow`.
#[middleware]
pub async fn method_not_allowed(request: Request, next: Next) -> laravel::Result<Response> {
    let (method, path) = (request.method().clone(), request.path().to_owned());
    let response = next.run(request).await;
    if response.status() != StatusCode::METHOD_NOT_ALLOWED || !path.starts_with("/api/") {
        return Ok(response);
    }

    let allowed = response
        .headers()
        .get("allow")
        .and_then(|allow| allow.to_str().ok())
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(", ");
    let route = path.trim_start_matches('/');
    let message = format!("The {method} method is not supported for route {route}. Supported methods: {allowed}.");

    Ok(php_response(StatusCode::METHOD_NOT_ALLOWED, &message).with_header("allow", allowed))
}

fn php_response(status: StatusCode, message: &str) -> Response {
    let body = php_json::pretty(&json!({ "message": message }));
    (status, body)
        .into_response()
        .with_header("content-type", "application/json")
}
