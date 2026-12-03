use std::{
    env, fmt,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    str::FromStr,
};

use percent_encoding::percent_decode_str;
use sqlx::{
    ConnectOptions,
    postgres::{PgConnectOptions, PgSslMode},
};
use thiserror::Error;
use url::{Host, Url};

use super::StorageError;

// PgConnectOptions 0.9.1 reads these in new_without_pgpass or apply_pgpass.
pub(crate) const SQLX_PG_ENV: [&str; 13] = [
    "PGHOST",
    "PGHOSTADDR",
    "PGPORT",
    "PGUSER",
    "PGPASSWORD",
    "PGDATABASE",
    "PGPASSFILE",
    "PGSSLMODE",
    "PGSSLROOTCERT",
    "PGSSLCERT",
    "PGSSLKEY",
    "PGAPPNAME",
    "PGOPTIONS",
];

pub struct DatabaseConfig {
    endpoint: SocketAddr,
    username: String,
    password: String,
    database: String,
}

impl fmt::Debug for DatabaseConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

#[derive(Debug, Error)]
#[error("invalid Phase 1 PostgreSQL URL")]
pub struct DatabaseUrlError;

impl FromStr for DatabaseConfig {
    type Err = DatabaseUrlError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        if !matches!(
            input.split_once("://"),
            Some(("postgres" | "postgresql", _))
        ) || input.bytes().any(|byte| byte.is_ascii_control())
        {
            return Err(DatabaseUrlError);
        }
        let url = Url::parse(input).map_err(|_| DatabaseUrlError)?;
        let ip = match url.host() {
            Some(Host::Domain("localhost")) => IpAddr::V4(Ipv4Addr::LOCALHOST),
            Some(Host::Domain(host)) => host.parse().map_err(|_| DatabaseUrlError)?,
            Some(Host::Ipv4(ip)) => ip.into(),
            Some(Host::Ipv6(ip)) => ip.into(),
            None => return Err(DatabaseUrlError),
        };
        let port = url.port().unwrap_or(5432);
        if !ip.is_loopback() || port == 0 || url.fragment().is_some() {
            return Err(DatabaseUrlError);
        }

        let mut hostaddr = None;
        let mut sslmode = None;
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "hostaddr" if hostaddr.is_none() && value.parse::<IpAddr>().ok() == Some(ip) => {
                    hostaddr = Some(ip);
                }
                "sslmode" if sslmode.is_none() && value == "disable" => {
                    sslmode = Some(());
                }
                _ => return Err(DatabaseUrlError),
            }
        }

        let database = url.path().strip_prefix('/').ok_or(DatabaseUrlError)?;
        if database.contains('/') {
            return Err(DatabaseUrlError);
        }
        Ok(Self {
            endpoint: SocketAddr::new(ip, port),
            username: decode(url.username())?,
            password: decode(url.password().ok_or(DatabaseUrlError)?)?,
            database: decode(database)?,
        })
    }
}

fn decode(value: &str) -> Result<String, DatabaseUrlError> {
    let value = percent_decode_str(value)
        .decode_utf8()
        .map_err(|_| DatabaseUrlError)?;
    if value.is_empty() || value.contains('\0') {
        return Err(DatabaseUrlError);
    }
    Ok(value.into_owned())
}

impl DatabaseConfig {
    pub(super) fn connect_options(&self) -> Result<PgConnectOptions, StorageError> {
        for key in SQLX_PG_ENV {
            if env::var_os(key).is_some() {
                return Err(StorageError::DatabaseEnvironment(key));
            }
        }
        let ip = self.endpoint.ip();
        let host = ip.to_string();
        let options = PgConnectOptions::new_without_pgpass()
            .host(&host)
            .port(self.endpoint.port())
            .username(&self.username)
            .password(&self.password)
            .database(&self.database)
            .ssl_mode(PgSslMode::Disable)
            .disable_statement_logging();

        if !ip.is_loopback()
            || options.get_socket().is_some()
            || options.get_host() != host
            || options.get_port() != self.endpoint.port()
        {
            return Err(StorageError::Endpoint);
        }
        // SQLx 0.9.1 gives hostaddr priority over host for TCP and has no hostaddr getter.
        // Set it from the checked endpoint so this connection never resolves a name.
        Ok(options.hostaddr(ip))
    }
}
