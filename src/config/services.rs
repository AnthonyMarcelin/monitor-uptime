use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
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
