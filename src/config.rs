use std::fmt;

use axum::http::HeaderValue;

pub struct Config {
    pub database_url: String,
    pub jwt_secret: String,
    pub cors_origin: HeaderValue,
    pub port: u16,
}

#[derive(Debug)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid { name: &'static str, reason: &'static str },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Missing(name) => write!(f, "{name} must be set"),
            ConfigError::Invalid { name, reason } => write!(f, "{name} {reason}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let required = |name: &'static str| get(name).ok_or(ConfigError::Missing(name));

        let database_url = required("DATABASE_URL")?;

        let jwt_secret = required("JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            return Err(ConfigError::Invalid {
                name: "JWT_SECRET",
                reason: "must be at least 32 characters",
            });
        }

        let cors_origin = required("CORS_ORIGIN")?;
        let looks_like_origin = (cors_origin.starts_with("http://")
            || cors_origin.starts_with("https://"))
            && !cors_origin.ends_with('/');
        let cors_origin = cors_origin
            .parse()
            .ok()
            .filter(|_| looks_like_origin)
            .ok_or(ConfigError::Invalid {
                name: "CORS_ORIGIN",
                reason: "must look like http://localhost:3000 (no slash at the end)",
            })?;

        let port = match get("PORT") {
            Some(port) => port.parse().map_err(|_| ConfigError::Invalid {
                name: "PORT",
                reason: "must be a number from 0 to 65535",
            })?,
            None => 5000,
        };

        Ok(Config { database_url, jwt_secret, cors_origin, port })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(overrides: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let mut vars = vec![
            ("DATABASE_URL", "postgres://localhost/test"),
            ("JWT_SECRET", "a-secret-that-is-only-used-in-tests"),
            ("CORS_ORIGIN", "http://localhost:3000"),
        ];
        vars.extend_from_slice(overrides);

        let vars: Vec<(String, String)> = vars
            .into_iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();

        move |name| {
            vars.iter()
                .rev()
                .find(|(n, _)| n == name)
                .map(|(_, value)| value.clone())
                .filter(|value| !value.is_empty())
        }
    }

    fn error(overrides: &[(&str, &str)]) -> String {
        match Config::from_lookup(lookup(overrides)) {
            Ok(_) => panic!("expected an error"),
            Err(err) => err.to_string(),
        }
    }

    #[test]
    fn port_defaults_to_5000() {
        let config = Config::from_lookup(lookup(&[])).unwrap();
        assert_eq!(config.port, 5000);
    }

    #[test]
    fn port_can_be_set() {
        let config = Config::from_lookup(lookup(&[("PORT", "8080")])).unwrap();
        assert_eq!(config.port, 8080);
    }

    #[test]
    fn reports_bad_settings_clearly() {
        assert_eq!(error(&[("JWT_SECRET", "")]), "JWT_SECRET must be set");
        assert_eq!(error(&[("JWT_SECRET", "short")]), "JWT_SECRET must be at least 32 characters");
        for origin in ["localhost:3000", "http://localhost:3000/"] {
            assert_eq!(
                error(&[("CORS_ORIGIN", origin)]),
                "CORS_ORIGIN must look like http://localhost:3000 (no slash at the end)"
            );
        }
        assert_eq!(error(&[("PORT", "abc")]), "PORT must be a number from 0 to 65535");
        assert_eq!(error(&[("PORT", "99999")]), "PORT must be a number from 0 to 65535");
    }
}