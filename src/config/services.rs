use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Proxies {
    #[env("TRUSTED_PROXIES", default = "10.0.0.0/8,172.16.0.0/12,192.168.0.0/16")]
    pub trusted: String,
}

impl Proxies {
    pub fn networks(&self) -> Vec<&str> {
        self.trusted
            .split(',')
            .map(str::trim)
            .filter(|network| !network.is_empty())
            .collect()
    }
}

#[derive(Debug, Clone, Section)]
pub struct Brevo {
    #[env("BREVO_API_KEY")]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Telegram {
    #[env("TELEGRAM_BOT_TOKEN")]
    pub bot_token: Option<String>,
}

impl Telegram {
    pub fn token(&self) -> Option<&str> {
        self.bot_token.as_deref().filter(|token| !token.is_empty())
    }
}
