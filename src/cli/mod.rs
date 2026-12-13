use std::{
    error::Error as _,
    io::{self, Write as _},
    process,
};

use clap::{
    Parser, Subcommand,
    error::{ContextKind, ErrorKind},
};
use thiserror::Error;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{Layer, filter::Targets, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{
    config::{Config, LogFormat},
    domain::DomainError,
};

pub mod api_key;

/// `bin_name` is fixed: clap otherwise names the program in usage and help after `argv[0]`,
/// which the caller chooses and may set to anything, a secret included.
#[derive(Parser)]
#[command(name = "ie", bin_name = "ie", version, about = "Integration Engine")]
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
    /// Manage API keys and their permissions on connections.
    #[command(subcommand)]
    ApiKey(api_key::ApiKeyCommand),
}

/// Parses the command line like `Cli::parse`, but a usage error never repeats what was typed.
/// clap's own messages quote rejected values and unknown arguments, and a value typed in the
/// wrong place may be a secret, such as an API key given instead of its ID. Help and version
/// are printed by clap as before. A usage error exits with clap's code, 2.
pub fn parse() -> Cli {
    Cli::try_parse().unwrap_or_else(|error| match error.kind() {
        ErrorKind::DisplayHelp
        | ErrorKind::DisplayVersion
        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => error.exit(),
        _ => {
            let _ = io::stderr().write_all(usage_error(&error).as_bytes());
            process::exit(error.exit_code())
        }
    })
}

/// The diagnostic of a usage error, built only from what the command defines: the kind of
/// error, the argument it concerns as the command names it (`<ID>`, `--name <NAME>`), the
/// values the argument accepts, the reason a value was rejected when it is a [`DomainError`]
/// (whose messages never include the value), and the usage line.
pub fn usage_error(error: &clap::Error) -> String {
    let defined = |kind| error.get(kind).map(ToString::to_string);
    let argument = defined(ContextKind::InvalidArg).map_or_else(
        || "an argument".to_owned(),
        |argument| format!("'{argument}'"),
    );
    let problem = match error.kind() {
        ErrorKind::InvalidValue => match defined(ContextKind::ValidValue) {
            Some(valid) => format!("invalid value for {argument} [possible values: {valid}]"),
            None => format!("invalid value for {argument}"),
        },
        ErrorKind::ValueValidation => {
            match error
                .source()
                .and_then(|source| source.downcast_ref::<DomainError>())
            {
                Some(reason) => format!("invalid value for {argument}: {reason}"),
                None => format!("invalid value for {argument}"),
            }
        }
        // The context of these holds what was typed.
        ErrorKind::UnknownArgument => "unexpected argument".to_owned(),
        ErrorKind::InvalidSubcommand => "unrecognized subcommand".to_owned(),
        ErrorKind::ArgumentConflict => "arguments that cannot be used together".to_owned(),
        ErrorKind::NoEquals => format!("an equal sign is needed to give a value to {argument}"),
        ErrorKind::TooManyValues | ErrorKind::TooFewValues | ErrorKind::WrongNumberOfValues => {
            format!("wrong number of values for {argument}")
        }
        ErrorKind::MissingRequiredArgument => match defined(ContextKind::InvalidArg) {
            Some(missing) => format!("missing required arguments: {missing}"),
            None => "missing required arguments".to_owned(),
        },
        ErrorKind::MissingSubcommand => "a subcommand is required".to_owned(),
        ErrorKind::InvalidUtf8 => "an argument is not valid UTF-8".to_owned(),
        _ => "invalid arguments".to_owned(),
    };
    let mut message = format!("error: {problem}\n");
    if let Some(usage) = defined(ContextKind::Usage) {
        message.push_str(&format!("\n{usage}\n"));
    }
    message.push_str("\nFor more information, try '--help'.\n");
    message
}

#[derive(Debug, Error)]
#[error("could not initialize logging")]
pub struct LoggingError;

pub fn init_logging(config: &Config) -> Result<(), LoggingError> {
    let targets = log_targets(config.log_level);
    let layer = tracing_subscriber::fmt::layer().with_writer(std::io::stderr);
    let registry = tracing_subscriber::registry();
    match config.log_format {
        LogFormat::Text => registry.with(layer.with_filter(targets)).try_init(),
        LogFormat::Json => registry.with(layer.json().with_filter(targets)).try_init(),
    }
    .map_err(|_| LoggingError)
}

/// The log records kept: IE's own, up to `level`. Every other target is left out, the
/// dependencies' included (`hyper_util` logs the hosts it connects to at DEBUG and TRACE).
pub(crate) fn log_targets(level: LevelFilter) -> Targets {
    Targets::new()
        .with_target("ie", level)
        .with_target("integration_engine", level)
}

#[cfg(test)]
mod tests;
