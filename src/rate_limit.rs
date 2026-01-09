use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Rate limit exceeded. Discord allows 30 requests per minute per webhook.")]
    RateLimitExceeded,

    #[error("Invalid webhook payload: {0}")]
    InvalidPayload(String),

    #[error("Discord API error: {0} - {1}")]
    DiscordApiError(u16, String),

    #[error("Request error: {0}")]
    RequestError(#[from] reqwest::Error),
}

impl IntoResponse for AppError {
    #[inline]
    fn into_response(self) -> Response {
        let (status, error_message) = match self {
            AppError::RateLimitExceeded => (
                StatusCode::TOO_MANY_REQUESTS,
                "Rate limit exceeded. Please slow down your requests.".to_string(),
            ),
            AppError::InvalidPayload(msg) => {
                (StatusCode::BAD_REQUEST, format!("Invalid payload: {}", msg))
            }
            AppError::DiscordApiError(code, msg) => (
                StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY),
                format!("Discord API error: {}", msg),
            ),
            AppError::RequestError(err) => {
                (StatusCode::BAD_GATEWAY, format!("Request failed: {}", err))
            }
        };

        let body = Json(sonic_rs::json!({
            "error": error_message,
        }));

        (status, body).into_response()
    }
}
