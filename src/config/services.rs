use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The PHP app's `config/services.php` `discord` entry. Without a webhook URL, alerts do nothing.
#[derive(Debug, Clone, Section)]
pub struct Discord {
    #[env("DISCORD_WEBHOOK_URL")]
    pub webhook_url: Option<String>,
}
