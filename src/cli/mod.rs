use clap::{Parser, Subcommand};
use thiserror::Error;
use tracing_subscriber::{Layer, filter::Targets, layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::{Config, LogFormat};

#[derive(Parser)]
#[command(name = "ie", version, about = "Integration Engine")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Start the HTTP server.
    Serve,
    /// Validate configuration, the PostgreSQL connection and the migration history.
    Doctor,
    /// Apply pending database migrations. Run it while IE is stopped.
    Migrate,
}

#[derive(Debug, Error)]
#[error("could not initialize logging")]
pub struct LoggingError;

pub fn init_logging(config: &Config) -> Result<(), LoggingError> {
    let targets = Targets::new()
        .with_target("ie", config.log_level)
        .with_target("integration_engine", config.log_level);
    let layer = tracing_subscriber::fmt::layer().with_writer(std::io::stderr);
    let registry = tracing_subscriber::registry();
    match config.log_format {
        LogFormat::Text => registry.with(layer.with_filter(targets)).try_init(),
        LogFormat::Json => registry.with(layer.json().with_filter(targets)).try_init(),
    }
    .map_err(|_| LoggingError)
}
