use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    process::ExitCode,
    time::Duration,
};

use pemira_backend::{AppState, MIGRASI, app, config, config::Config, log, seed};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> ExitCode {
    let perintah = std::env::args().nth(1).unwrap_or_else(|| "serve".into());

    // Dipakai healthcheck Docker: tidak butuh rahasia apa pun.
    if perintah == "healthcheck" {
        return match healthcheck() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("healthcheck gagal: {error}");
                ExitCode::FAILURE
            }
        };
    }

    let config = Config::from_env();
    log::pasang(config.as_ref().map_or("info", |c| c.log_level.as_str()));

    let result = match config {
        Ok(config) => match perintah.as_str() {
            "serve" => serve(config).await,
            "migrate" => migrate(config).await,
            "seed" => isi_awal(config).await,
            _ => Err("perintah tidak dikenal (serve | migrate | seed | healthcheck)".into()),
        },
        Err(error) => Err(error),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "berhenti karena error");
            ExitCode::FAILURE
        }
    }
}

fn pool(config: &Config) -> Result<PgPool, String> {
    // `connect_lazy`: server tetap hidup walau DB belum siap; /health yang melapor.
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&config.database_url)
        .map_err(|_| "DATABASE_URL tidak valid".into())
}

async fn serve(config: Config) -> Result<(), String> {
    let db = pool(&config)?;
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .map_err(|error| format!("gagal membuka port {}: {error}", config.port))?;
    tracing::info!(port = config.port, "server siap");

    let mut state = AppState::new(db, config.cookie_secure, config.totp_enc_key);
    state.izinkan_reset = config.izinkan_reset;
    tracing::info!(izinkan_reset = state.izinkan_reset, "fitur reset voting");
    let app = app(state);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .map_err(|error| error.to_string())
}

async fn migrate(config: Config) -> Result<(), String> {
    MIGRASI
        .run(&pool(&config)?)
        .await
        .map_err(|error| format!("migrasi gagal: {error}"))?;
    tracing::info!("migrasi selesai");
    Ok(())
}

async fn isi_awal(config: Config) -> Result<(), String> {
    let akun = seed::jalankan(
        &pool(&config)?,
        &config.totp_enc_key,
        &config.totp_issuer,
        &config.seed_status,
    )
    .await?;

    // Sengaja bukan lewat log: hanya tampil di terminal yang menjalankan seed.
    println!("\nAKUN DEMO (hanya dicetak SEKALI, catat sekarang)\n");
    for a in akun {
        println!("{:<10} {:<9} {}", a.username, a.role, a.password);
        if let Some(uri) = a.otpauth {
            println!("           {uri}");
        }
    }
    Ok(())
}

/// GET /health ke server lokal tanpa curl (image tidak memuatnya).
fn healthcheck() -> Result<(), String> {
    let port = config::port(std::env::var("PORT").ok())?;
    let alamat = SocketAddr::from(([127, 0, 0, 1], port));
    let batas = Duration::from_secs(4);
    let io = |e: std::io::Error| e.to_string();

    let mut stream = TcpStream::connect_timeout(&alamat, batas).map_err(io)?;
    stream.set_read_timeout(Some(batas)).map_err(io)?;
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .map_err(io)?;
    let mut jawaban = String::new();
    stream.read_to_string(&mut jawaban).map_err(io)?;
    if jawaban.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err("status bukan 200".into())
    }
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
