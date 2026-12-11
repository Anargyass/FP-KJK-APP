use axum::{Json, extract::State, http::StatusCode};
use serde_json::{Value, json};

use crate::AppState;

/// GET /health (KONTRAK B3): hanya status, tanpa info lain.
pub async fn health(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => (StatusCode::OK, Json(json!({"status": "ok", "db": "ok"}))),
        Err(error) => {
            tracing::error!(%error, "health check database gagal");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({"status": "error", "db": "error"})),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use sqlx::postgres::PgPoolOptions;
    use std::time::Duration;
    use tower::ServiceExt;

    #[tokio::test]
    async fn database_mati_menjawab_503() {
        let db = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(1))
            .connect_lazy("postgres://x:y@127.0.0.1:1/z")
            .unwrap();
        let res = crate::app(AppState {
            db,
            cookie_secure: false,
        })
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
        assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body, json!({"status": "error", "db": "error"}));
    }
}
