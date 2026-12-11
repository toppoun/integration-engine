use std::{
    collections::HashMap,
    env,
    fmt::{self, Debug},
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::Path,
};

use thiserror::Error;
use tracing::level_filters::LevelFilter;

use crate::{
    storage::{DatabaseConfig, MAX_POOL_CONNECTIONS, SQLX_PG_ENV},
    transport::MaxConcurrentRequests,
};

const HOST: &str = "IE_SERVER_HOST";
const PORT: &str = "IE_SERVER_PORT";
const DATABASE_URL: &str = "IE_DATABASE_URL";
const MAX_CONNECTIONS: &str = "IE_DATABASE_MAX_CONNECTIONS";
const LOG_LEVEL: &str = "IE_LOG_LEVEL";
const LOG_FORMAT: &str = "IE_LOG_FORMAT";
const HTTP_MAX_CONCURRENT_REQUESTS: &str = "IE_HTTP_MAX_CONCURRENT_REQUESTS";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFormat {
    Text,
    Json,
}

pub struct Config {
    pub listen_addr: SocketAddr,
    pub database_max_connections: u32,
    pub log_level: LevelFilter,
    pub log_format: LogFormat,
    pub database: DatabaseConfig,
    /// Read and checked at startup; `serve` does not use it until Phase 6.
    pub http_max_concurrent_requests: MaxConcurrentRequests,
}

impl Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("listen_addr", &self.listen_addr)
            .field("database_max_connections", &self.database_max_connections)
            .field("log_level", &self.log_level)
            .field("log_format", &self.log_format)
            .field("database", &self.database)
            .field(
                "http_max_concurrent_requests",
                &self.http_max_concurrent_requests,
            )
            .finish()
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not read .env ({0:?})")]
    DotenvIo(io::ErrorKind),
    #[error("invalid syntax in .env")]
    DotenvSyntax,
    #[error("{0} is required")]
    Missing(&'static str),
    #[error("{0} conflicts with IE_DATABASE_URL")]
    DatabaseEnvironment(&'static str),
    #[error("invalid {key}: expected {expected}")]
    Invalid {
        key: &'static str,
        expected: &'static str,
    },
}

impl Config {
    pub fn load() -> Result<Self, ConfigError> {
        let dotenv = read_dotenv(Path::new(".env"))?;
        Self::from_sources(&dotenv, |key| match env::var(key) {
            Ok(value) => Ok(Some(value)),
            Err(env::VarError::NotPresent) => Ok(None),
            Err(env::VarError::NotUnicode(_)) => Err(invalid(key, "a UTF-8 value")),
        })
    }

    fn from_sources(
        dotenv: &HashMap<String, String>,
        os: impl Fn(&'static str) -> Result<Option<String>, ConfigError>,
    ) -> Result<Self, ConfigError> {
        let value = |key| Ok::<_, ConfigError>(os(key)?.or_else(|| dotenv.get(key).cloned()));

        let host = match value(HOST)?.as_deref() {
            None | Some("localhost") => IpAddr::V4(Ipv4Addr::LOCALHOST),
            Some(host) => host
                .parse::<IpAddr>()
                .ok()
                .filter(IpAddr::is_loopback)
                .ok_or_else(|| invalid(HOST, "localhost or a loopback IP address"))?,
        };
        let port = match value(PORT)? {
            Some(port) => port
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or_else(|| invalid(PORT, "a port from 1 to 65535"))?,
            None => 8080,
        };
        let database_url = value(DATABASE_URL)?.ok_or(ConfigError::Missing(DATABASE_URL))?;
        for key in SQLX_PG_ENV {
            if value(key)?.is_some() {
                return Err(ConfigError::DatabaseEnvironment(key));
            }
        }
        let database = database_url.parse().map_err(|_| {
            invalid(
                DATABASE_URL,
                "a loopback PostgreSQL URL with a user, password and database",
            )
        })?;
        let database_max_connections = match value(MAX_CONNECTIONS)? {
            Some(max) => max
                .parse::<u32>()
                .ok()
                .filter(|max| (1..=MAX_POOL_CONNECTIONS).contains(max))
                .ok_or_else(|| invalid(MAX_CONNECTIONS, "a connection count from 1 to 100"))?,
            None => 5,
        };
        let log_level = match value(LOG_LEVEL)?.as_deref() {
            None | Some("info") => LevelFilter::INFO,
            Some("off") => LevelFilter::OFF,
            Some("error") => LevelFilter::ERROR,
            Some("warn") => LevelFilter::WARN,
            Some("debug") => LevelFilter::DEBUG,
            Some("trace") => LevelFilter::TRACE,
            Some(_) => {
                return Err(invalid(
                    LOG_LEVEL,
                    "off, error, warn, info, debug, or trace",
                ));
            }
        };
        let log_format = match value(LOG_FORMAT)?.as_deref() {
            None | Some("text") => LogFormat::Text,
            Some("json") => LogFormat::Json,
            Some(_) => return Err(invalid(LOG_FORMAT, "text or json")),
        };
        let http_max_concurrent_requests = match value(HTTP_MAX_CONCURRENT_REQUESTS)? {
            Some(max) => max
                .parse::<u32>()
                .ok()
                .and_then(|max| MaxConcurrentRequests::new(max).ok())
                .ok_or_else(|| {
                    invalid(
                        HTTP_MAX_CONCURRENT_REQUESTS,
                        "a request count from 1 to 128",
                    )
                })?,
            None => MaxConcurrentRequests::DEFAULT,
        };

        Ok(Self {
            listen_addr: SocketAddr::new(host, port),
            database_max_connections,
            log_level,
            log_format,
            database,
            http_max_concurrent_requests,
        })
    }
}

fn read_dotenv(path: &Path) -> Result<HashMap<String, String>, ConfigError> {
    let entries = match dotenvy::from_path_iter(path) {
        Ok(entries) => entries,
        Err(dotenvy::Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(HashMap::new());
        }
        Err(dotenvy::Error::Io(error)) => return Err(ConfigError::DotenvIo(error.kind())),
        Err(_) => return Err(ConfigError::DotenvSyntax),
    };
    let mut values = HashMap::new();
    for entry in entries {
        let (key, value) = match entry {
            Ok(entry) => entry,
            Err(dotenvy::Error::Io(error)) => return Err(ConfigError::DotenvIo(error.kind())),
            Err(_) => return Err(ConfigError::DotenvSyntax),
        };
        values.entry(key).or_insert(value);
    }
    Ok(values)
}

fn invalid(key: &'static str, expected: &'static str) -> ConfigError {
    ConfigError::Invalid { key, expected }
}

#[cfg(test)]
mod tests;
