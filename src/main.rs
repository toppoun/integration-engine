use std::{process::ExitCode, thread, time::Instant};

use anyhow::{Context, Result};
use clap::Parser;
use integration_engine::{
    api,
    cli::{self, Cli, Command},
    config::Config,
    storage,
};
use sqlx::PgPool;
use tokio::{net::TcpListener, runtime::Builder, sync::oneshot, time::timeout};

fn main() -> ExitCode {
    let args = Cli::parse();
    match run(args.command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ie: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<()> {
    let shutdown = match command {
        Command::Serve => Some(start_shutdown_watchdog()?),
        Command::Doctor => None,
    };
    let config = Config::load().context("configuration failed")?;
    cli::init_logging(&config)?;
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("could not start the Tokio runtime")?;
    let result = runtime.block_on(async {
        match shutdown {
            Some(shutdown) => run_server(config, shutdown).await,
            None => run_doctor(config).await,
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

async fn run_server(config: Config, mut shutdown: oneshot::Receiver<Instant>) -> Result<()> {
    let (pool, listener) = tokio::select! {
        biased;
        _ = &mut shutdown => return Ok(()),
        result = async {
            let pool = open_pool(&config).await?;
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
    timeout(api::SHUTDOWN_TIMEOUT, pool.close())
        .await
        .context("timed out closing the PostgreSQL connection pool")?;
    println!("Configuration valid. PostgreSQL is reachable.");
    Ok(())
}
