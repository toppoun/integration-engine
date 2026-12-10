use std::{io, process::ExitCode, thread, time::Instant};

use anyhow::{Context, Result};
use integration_engine::{
    api,
    cli::{self, Command, api_key::ApiKeyCommand},
    config::Config,
    storage::{self, PostgresStore, migration},
};
use sqlx::PgPool;
use tokio::{net::TcpListener, runtime::Builder, sync::oneshot, time::timeout};

fn main() -> ExitCode {
    let args = cli::parse();
    match run(args.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ie: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// A command ready to run. `serve` registers its shutdown signals before anything else.
enum Task {
    Serve(oneshot::Receiver<Instant>),
    Doctor,
    Migrate,
    ApiKey(ApiKeyCommand),
}

fn run(command: Command) -> Result<()> {
    let task = match command {
        Command::Serve => Task::Serve(start_shutdown_watchdog()?),
        Command::Doctor => Task::Doctor,
        Command::Migrate => Task::Migrate,
        Command::ApiKey(command) => Task::ApiKey(command),
    };
    let config = Config::load().context("configuration failed")?;
    cli::init_logging(&config)?;
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("could not start the Tokio runtime")?;
    let result = runtime.block_on(async {
        match task {
            Task::Serve(shutdown) => run_server(config, shutdown).await,
            Task::Doctor => run_doctor(config).await,
            Task::Migrate => run_migrate(config).await,
            Task::ApiKey(command) => run_api_key(config, command).await,
        }
    });
    // Application cleanup has its own deadline. Do not wait again for runtime tasks.
    runtime.shutdown_background();
    result
}

fn start_shutdown_watchdog() -> Result<oneshot::Receiver<Instant>> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .context("could not start the shutdown signal runtime")?;
    let signal = {
        let _entered = runtime.enter();
        api::shutdown_signal()?
    };
    let (stop, stopped) = oneshot::channel();
    thread::Builder::new()
        .name("ie-shutdown".into())
        .spawn(move || {
            runtime.block_on(signal);
            let deadline = Instant::now() + api::SHUTDOWN_TIMEOUT;
            let _ = stop.send(deadline);
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
            // A blocking stderr write or flush may hold a lock needed by the main thread.
            // Terminate without writing a final diagnostic from this thread.
            force_exit();
        })
        .context("could not start the shutdown watchdog")?;
    Ok(stopped)
}

#[cfg(unix)]
fn force_exit() -> ! {
    // SAFETY: _exit takes only a numeric status and bypasses process cleanup.
    unsafe { libc::_exit(1) }
}

#[cfg(windows)]
fn force_exit() -> ! {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

    // SAFETY: The pseudo-handle is valid for the current process and needs no cleanup.
    unsafe { TerminateProcess(GetCurrentProcess(), 1) };
    std::process::exit(1)
}

async fn open_pool(config: &Config) -> Result<PgPool> {
    let pool = storage::connect(&config.database, config.database_max_connections)
        .await
        .context("could not open the PostgreSQL connection pool")?;
    timeout(storage::ACQUIRE_TIMEOUT, storage::check(&pool))
        .await
        .context("startup PostgreSQL check timed out")?
        .context("startup PostgreSQL check failed")?;

    Ok(pool)
}

/// `serve` and `doctor` never apply migrations. They only read the history and refuse a
/// database whose history does not match this build.
async fn check_migrations(pool: &PgPool) -> Result<()> {
    timeout(
        storage::ACQUIRE_TIMEOUT,
        migration::check_history(pool, migration::embedded()),
    )
    .await
    .context("migration history check timed out")?
    .context("migration history check failed")
}

async fn run_server(config: Config, mut shutdown: oneshot::Receiver<Instant>) -> Result<()> {
    let (pool, listener) = tokio::select! {
        biased;
        _ = &mut shutdown => return Ok(()),
        result = async {
            let pool = open_pool(&config).await?;
            check_migrations(&pool).await?;
            let listener = TcpListener::bind(config.listen_addr)
                .await
                .with_context(|| format!("could not bind HTTP listener on {}", config.listen_addr))?;
            Ok::<_, anyhow::Error>((pool, listener))
        } => result?,
    };
    api::serve(listener, pool, async {
        shutdown
            .await
            .expect("shutdown signal thread stopped")
            .into()
    })
    .await?;
    tracing::info!("shutdown complete");
    Ok(())
}

async fn run_doctor(config: Config) -> Result<()> {
    let pool = open_pool(&config).await?;
    let checked = check_migrations(&pool).await;
    timeout(api::SHUTDOWN_TIMEOUT, pool.close())
        .await
        .context("timed out closing the PostgreSQL connection pool")?;
    checked?;
    println!("Configuration valid. PostgreSQL is reachable.");
    println!("Database migrations are up to date.");
    Ok(())
}

async fn run_migrate(config: Config) -> Result<()> {
    let result = migration::migrate(&config.database, migration::embedded()).await;
    let applied = match &result {
        Ok(applied) => applied,
        Err(failure) => &failure.applied,
    };
    for version in applied {
        println!("Applied migration {version}.");
    }
    match result {
        Ok(_) => {
            println!("Database migrations are up to date.");
            Ok(())
        }
        Err(failure) => {
            // A cleanup failure after another failure is reported on its own line, so that it
            // does not hide what happened to the database.
            if let Some(cleanup) = failure.cleanup {
                eprintln!(
                    "ie: {:#}",
                    anyhow::Error::new(cleanup)
                        .context("the migration session did not end cleanly")
                );
            }
            Err(anyhow::Error::new(failure.error).context("migration failed"))
        }
    }
}

/// Runs an `api-key` command on a database whose migration history matches this build, like
/// `doctor`. The command's own error is reported before a failure to close the pool.
async fn run_api_key(config: Config, command: ApiKeyCommand) -> Result<()> {
    let pool = open_pool(&config).await?;
    let result = match check_migrations(&pool).await {
        Ok(()) => match PostgresStore::new(pool.clone()) {
            Ok(store) => cli::api_key::run(&store, command, &mut io::stdout())
                .await
                .map_err(anyhow::Error::new),
            Err(error) => {
                Err(anyhow::Error::new(error).context("could not use the PostgreSQL pool"))
            }
        },
        Err(error) => Err(error),
    };
    let closed = timeout(api::SHUTDOWN_TIMEOUT, pool.close()).await;
    result?;
    closed.context("timed out closing the PostgreSQL connection pool")
}
