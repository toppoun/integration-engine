use std::fs;

use super::*;

const DEV_URL: &str = "postgres://ie:dummy-secret@127.0.0.1:5432/ie";

fn config_with(key: &str, value: &str) -> Result<Config, ConfigError> {
    Config::from_sources(&HashMap::new(), |name| {
        Ok(if name == key {
            Some(value.to_owned())
        } else if name == DATABASE_URL {
            Some(DEV_URL.to_owned())
        } else {
            None
        })
    })
}

#[test]
fn defaults() {
    let config = config_with(DATABASE_URL, DEV_URL).unwrap();
    assert_eq!(config.listen_addr, "127.0.0.1:8080".parse().unwrap());
    assert_eq!(config.database_max_connections, 5);
    assert_eq!(config.log_level, LevelFilter::INFO);
    assert_eq!(config.log_format, LogFormat::Text);
    assert_eq!(config.http_max_concurrent_requests.get(), 16);
}

#[test]
fn os_overrides_dotenv_and_dotenv_overrides_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(".env");
    fs::write(
        &path,
        format!(
            "{DATABASE_URL}={DEV_URL}\n{HOST}=::1\n{PORT}=8000\n{LOG_FORMAT}=json\n\
             {HTTP_MAX_CONCURRENT_REQUESTS}=32\n"
        ),
    )
    .unwrap();
    let dotenv = read_dotenv(&path).unwrap();
    let config =
        Config::from_sources(&dotenv, |name| Ok((name == PORT).then(|| "8123".into()))).unwrap();
    assert_eq!(config.listen_addr, "[::1]:8123".parse().unwrap());
    assert_eq!(config.log_format, LogFormat::Json);
    assert_eq!(config.log_level, LevelFilter::INFO);
    assert_eq!(config.http_max_concurrent_requests.get(), 32);
    let config = Config::from_sources(&dotenv, |name| {
        Ok((name == HTTP_MAX_CONCURRENT_REQUESTS).then(|| "64".into()))
    })
    .unwrap();
    assert_eq!(config.http_max_concurrent_requests.get(), 64);

    let err =
        Config::from_sources(&dotenv, |name| Ok((name == PORT).then(String::new))).unwrap_err();
    assert!(matches!(err, ConfigError::Invalid { key: PORT, .. }));
}

#[test]
fn missing_database_url_is_an_error() {
    let config = Config::from_sources(&HashMap::new(), |_| Ok(None));
    assert!(matches!(config, Err(ConfigError::Missing(DATABASE_URL))));
}

#[test]
fn invalid_values_are_rejected() {
    for (key, value) in [
        (HOST, "0.0.0.0"),
        (HOST, "::"),
        (HOST, "192.0.2.1"),
        (HOST, "invalid-host"),
        (PORT, "zero"),
        (PORT, "0"),
        (PORT, "65536"),
        (DATABASE_URL, ""),
        (DATABASE_URL, "postgres://"),
        (DATABASE_URL, "https://127.0.0.1"),
        (DATABASE_URL, "postgres://127.0.0.1:invalid/ie"),
        (MAX_CONNECTIONS, "-1"),
        (MAX_CONNECTIONS, "0"),
        (MAX_CONNECTIONS, "101"),
        (MAX_CONNECTIONS, "4294967296"),
        (MAX_CONNECTIONS, "9999999999999999999999999999999999"),
        (MAX_CONNECTIONS, "many"),
        (LOG_LEVEL, "verbose"),
        (LOG_FORMAT, "xml"),
        (HTTP_MAX_CONCURRENT_REQUESTS, ""),
        (HTTP_MAX_CONCURRENT_REQUESTS, "0"),
        (HTTP_MAX_CONCURRENT_REQUESTS, "129"),
        (HTTP_MAX_CONCURRENT_REQUESTS, "-1"),
        (HTTP_MAX_CONCURRENT_REQUESTS, "16.0"),
        (HTTP_MAX_CONCURRENT_REQUESTS, "4294967296"),
        (HTTP_MAX_CONCURRENT_REQUESTS, "sixteen"),
    ] {
        assert!(
            matches!(config_with(key, value), Err(ConfigError::Invalid { key: found, .. }) if found == key),
            "accepted invalid {key}"
        );
    }
}

#[test]
fn pool_size_accepts_both_limits() {
    for (input, expected) in [("1", 1), ("100", 100)] {
        assert_eq!(
            config_with(MAX_CONNECTIONS, input)
                .unwrap()
                .database_max_connections,
            expected
        );
    }
}

#[test]
fn concurrent_requests_accept_both_limits() {
    for (input, expected) in [("1", 1), ("128", 128), ("016", 16)] {
        assert_eq!(
            config_with(HTTP_MAX_CONCURRENT_REQUESTS, input)
                .unwrap()
                .http_max_concurrent_requests
                .get(),
            expected
        );
    }
}

#[test]
fn database_url_rejects_implicit_and_conflicting_settings() {
    for url in [
        "postgres://ie:password@example.com/ie",
        "postgres://ie:password@192.0.2.1/ie",
        "postgres://ie:password@[::ffff:127.0.0.1]/ie",
        "postgres://ie:password@127.0.0.1:0/ie",
        "postgres://ie@127.0.0.1/ie",
        "postgres://:password@127.0.0.1/ie",
        "postgres://ie:password@127.0.0.1/",
        "postgres://ie:password@127.0.0.1/ie%00",
        "postgres://ie:password@%2Ftmp/ie",
        "postgres://ie:password@127.0.0.1/ie?host=%2Ftmp",
        "postgres://ie:password@127.0.0.1/ie?hostaddr=127.0.0.2",
        "postgres://ie:password@127.0.0.1/ie?hostaddr=127.0.0.1&hostaddr=127.0.0.1",
        "postgres://ie:password@127.0.0.1/ie?sslmode=require",
        "postgres://ie:password@127.0.0.1/ie?sslmode=disable&sslmode=disable",
        "postgres://ie:password@127.0.0.1/ie?options[search_path]=public",
        "postgres://ie:password@127.0.0.1/ie?password=override",
        "postgres://ie:password@127.0.0.1/ie#fragment",
    ] {
        assert!(config_with(DATABASE_URL, url).is_err(), "accepted {url}");
    }
    for url in [
        "postgresql://ie:pass%40word@localhost/ie",
        "postgres://ie:password@[::1]:1234/ie?hostaddr=::1&sslmode=disable",
        "postgres://ie:password@127.0.0.1/ie?hostaddr=127.0.0.1",
    ] {
        assert!(config_with(DATABASE_URL, url).is_ok(), "rejected {url}");
    }
}

#[test]
fn dotenv_rejects_postgres_settings_without_disclosing_values() {
    let dotenv = HashMap::from([
        (DATABASE_URL.to_owned(), DEV_URL.to_owned()),
        (
            "PGOPTIONS".to_owned(),
            "private-postgres-settings".to_owned(),
        ),
    ]);
    let error = Config::from_sources(&dotenv, |_| Ok(None)).unwrap_err();
    assert!(matches!(
        error,
        ConfigError::DatabaseEnvironment("PGOPTIONS")
    ));
    assert!(!format!("{error:?} {error}").contains("private-postgres-settings"));
}

#[test]
fn config_debug_hides_connection_details() {
    let config = config_with(DATABASE_URL, DEV_URL).unwrap();
    let debug = format!("{config:?}");
    assert!(debug.contains("[redacted]"));
    assert!(!debug.contains(DEV_URL));
    assert!(!debug.contains("dummy-secret"));
}

#[test]
fn configuration_errors_hide_secret_values() {
    let err = config_with(
        DATABASE_URL,
        "postgres://ie:dummy-secret@127.0.0.1:invalid/ie",
    )
    .unwrap_err();
    assert!(!format!("{err:?} {err}").contains("dummy-secret"));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(".env");
    fs::write(&path, "IE_DATABASE_URL=\"dummy-secret\n").unwrap();
    let err = read_dotenv(&path).unwrap_err();
    assert!(matches!(err, ConfigError::DotenvSyntax));
    assert!(!format!("{err:?} {err}").contains("dummy-secret"));
}
