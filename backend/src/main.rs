use std::{process::ExitCode, time::Duration};

use pemira_backend::{AppState, app, config::Config};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    let config = Config::from_env();

    // Semua log aplikasi berformat JSON, satu baris per kejadian, ke stdout.
    let level = config.as_ref().map_or("info", |c| c.log_level.as_str());
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(EnvFilter::new(level))
        .init();

    let result = match config {
        Ok(config) => run(config).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "server berhenti karena error");
            ExitCode::FAILURE
        }
    }
}

async fn run(config: Config) -> Result<(), String> {
    // `connect_lazy`: server tetap hidup walau DB belum siap; /health yang melapor.
    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&config.database_url)
        .map_err(|error| format!("DATABASE_URL tidak valid: {error}"))?;

    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .map_err(|error| format!("gagal membuka port {}: {error}", config.port))?;
    tracing::info!(port = config.port, "server siap");

    axum::serve(listener, app(AppState { db }))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|error| error.to_string())
}

/// Berhenti rapi saat `docker stop` (SIGTERM) atau Ctrl+C.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
