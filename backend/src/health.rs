use crate::{AppState, error::ApiError};
use axum::http::StatusCode;
use axum::{Json, extract::State};
use serde_json::{Value, json};

/// GET /health: 200 bila database menjawab, 503 bila tidak.
pub async fn health(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => Ok(Json(json!({ "status": "ok" }))),
        Err(error) => {
            // Detail error hanya ke log server, tidak ke pemanggil.
            tracing::error!(%error, "health check database gagal");
            Err(ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "Database tidak dapat dihubungi",
            ))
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

    async fn call(url: &str) -> (StatusCode, Value) {
        let db = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(1))
            .connect_lazy(url)
            .unwrap();
        let res = crate::app(AppState { db })
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let body = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap())
    }

    #[tokio::test]
    async fn database_mati_menjawab_503_dengan_error_seragam() {
        let (status, body) = call("postgres://x:y@127.0.0.1:1/z").await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(
            body,
            serde_json::json!({"message": "Database tidak dapat dihubungi", "errors": {}})
        );
    }
}
