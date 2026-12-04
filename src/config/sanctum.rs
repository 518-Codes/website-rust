use laravel::config::Section;

/// The PHP app's `config/sanctum.php`, for the API tokens both apps issue and accept.
#[derive(Debug, Clone, Section)]
pub struct Sanctum {
    /// Prepended to every new token's plain text, such as `518_`, so secret scanners can spot leaked
    /// tokens. It's part of the hashed text, so changing it doesn't invalidate existing tokens.
    #[env("SANCTUM_TOKEN_PREFIX", default = "")]
    pub token_prefix: String,
}
