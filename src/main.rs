use ahash::RandomState;
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect},
    routing::{get, post},
    Json, Router,
};
use bytes::Bytes;
use compact_str::CompactString;
use dashmap::DashMap;
use governor::state::InMemoryState;
use governor::{Quota, RateLimiter};
use nonzero_ext::nonzero;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::CorsLayer;
use tracing::{info, warn};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod models;
mod rate_limit;

use models::*;
use rate_limit::*;

type WebhookRateLimiter = RateLimiter<
    CompactString,
    DashMap<CompactString, InMemoryState>,
    governor::clock::DefaultClock,
>;

#[derive(Clone)]
struct AppState {
    client: reqwest::Client,
    rate_limiters: Arc<DashMap<CompactString, Arc<WebhookRateLimiter>, RandomState>>,
    requests_per_minute: u32,
    skip_validation: bool,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "webhook_proxy=info,tower_http=info".into()),
        )
        .init();

    dotenvy::dotenv().ok();

    let requests_per_minute: u32 = std::env::var("RATE_LIMIT_PER_MINUTE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);

    let skip_validation = std::env::var("SKIP_VALIDATION")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    if skip_validation {
        warn!("validation disabled for all requests");
    }

    info!(
        "rate limit: {} requests/min per webhook",
        requests_per_minute
    );

    let client = reqwest::Client::builder()
        .pool_max_idle_per_host(256)
        .pool_idle_timeout(Duration::from_secs(90))
        .timeout(Duration::from_secs(10))
        .tcp_keepalive(Duration::from_secs(60))
        .tcp_nodelay(true)
        .http2_keep_alive_interval(Duration::from_secs(30))
        .http2_keep_alive_timeout(Duration::from_secs(10))
        .build()
        .expect("Failed to create HTTP client");

    let state = AppState {
        client,
        rate_limiters: Arc::new(DashMap::with_hasher(RandomState::new())),
        requests_per_minute,
        skip_validation,
    };

    let app = Router::new()
        .route("/", get(redirect_to_github))
        .route("/health", get(health_check))
        .route(
            "/api/webhooks/:webhook_id/:webhook_token",
            post(proxy_webhook),
        )
        .layer(CorsLayer::permissive())
        .with_state(state);

    let port = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let addr = format!("0.0.0.0:{}", port);
    info!("server listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind to address");

    axum::serve(listener, app)
        .await
        .expect("Server failed to start");
}

async fn redirect_to_github() -> Redirect {
    Redirect::permanent("https://github.com/serieshr/Discord-Webhook-Proxy")
}

#[inline(always)]
async fn health_check() -> impl IntoResponse {
    Json(sonic_rs::json!({
        "status": "ok",
        "message": "Discord Webhook Proxy is running"
    }))
}

#[inline(always)]
async fn proxy_webhook(
    State(state): State<AppState>,
    Path((webhook_id, webhook_token)): Path<(String, String)>,
    Query(params): Query<WebhookQueryParams>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let rate_limit_key = CompactString::from(format!("{}_{}", webhook_id, webhook_token));

    let requests_per_minute = state.requests_per_minute;
    let rate_limiter = state
        .rate_limiters
        .entry(rate_limit_key.clone())
        .or_insert_with(|| {
            Arc::new(RateLimiter::dashmap(Quota::per_minute(
                std::num::NonZeroU32::new(requests_per_minute).unwrap_or(nonzero!(30u32)),
            )))
        })
        .clone();

    if rate_limiter.check_key(&rate_limit_key).is_err() {
        warn!("rate limit hit: webhook={}", webhook_id);
        return Err(AppError::RateLimitExceeded);
    }

    let mut discord_url = String::with_capacity(128);
    discord_url.push_str("https://discord.com/api/webhooks/");
    discord_url.push_str(&webhook_id);
    discord_url.push('/');
    discord_url.push_str(&webhook_token);

    if params.wait || params.thread_id.is_some() {
        discord_url.push('?');
        if params.wait {
            discord_url.push_str("wait=true");
        }
        if let Some(thread_id) = params.thread_id {
            if params.wait {
                discord_url.push('&');
            }
            discord_url.push_str("thread_id=");
            discord_url.push_str(&thread_id);
        }
    }

    let content_type = headers.get("content-type").and_then(|v| v.to_str().ok());

    let body_for_retry = body.clone();

    let response = if let Some(ct) = content_type {
        if ct.contains("multipart/form-data") {
            state
                .client
                .post(&discord_url)
                .header("Content-Type", ct)
                .body(body)
                .send()
                .await?
        } else if state.skip_validation {
            state
                .client
                .post(&discord_url)
                .header("Content-Type", "application/json")
                .body(body)
                .send()
                .await?
        } else {
            let webhook_payload: WebhookPayload = sonic_rs::from_slice(&body)
                .map_err(|e| AppError::InvalidPayload(format!("Invalid JSON: {}", e)))?;

            webhook_payload.validate()?;

            state
                .client
                .post(&discord_url)
                .header("Content-Type", "application/json")
                .body(body)
                .send()
                .await?
        }
    } else if state.skip_validation {
        state
            .client
            .post(&discord_url)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?
    } else {
        let webhook_payload: WebhookPayload = sonic_rs::from_slice(&body)
            .map_err(|e| AppError::InvalidPayload(format!("Invalid JSON: {}", e)))?;

        webhook_payload.validate()?;

        state
            .client
            .post(&discord_url)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?
    };

    let status = response.status();

    if status.as_u16() == 429 {
        let response_body = response.text().await?;
        if let Ok(rate_limit_data) = sonic_rs::from_str::<serde_json::Value>(&response_body) {
            if let Some(retry_after) = rate_limit_data["retry_after"].as_f64() {
                let wait_ms = (retry_after * 1000.0) as u64;
                tokio::time::sleep(Duration::from_millis(wait_ms)).await;

                let retry_response = if let Some(ct) = content_type {
                    if ct.contains("multipart/form-data") {
                        state
                            .client
                            .post(&discord_url)
                            .header("Content-Type", ct)
                            .body(body_for_retry)
                            .send()
                            .await?
                    } else {
                        state
                            .client
                            .post(&discord_url)
                            .header("Content-Type", "application/json")
                            .body(body_for_retry)
                            .send()
                            .await?
                    }
                } else {
                    state
                        .client
                        .post(&discord_url)
                        .header("Content-Type", "application/json")
                        .body(body_for_retry)
                        .send()
                        .await?
                };

                let retry_status = retry_response.status();
                let retry_body = retry_response.text().await?;

                if !retry_status.is_success() {
                    warn!(
                        "discord returned {} after retry: {}",
                        retry_status, retry_body
                    );
                    return Err(AppError::DiscordApiError(retry_status.as_u16(), retry_body));
                }

                return Ok((StatusCode::OK, retry_body));
            }
        }
        return Err(AppError::DiscordApiError(429, response_body));
    }

    if !status.is_success() {
        let response_body = response.text().await?;
        warn!("discord returned {}: {}", status, response_body);
        return Err(AppError::DiscordApiError(status.as_u16(), response_body));
    }

    let response_body = response.text().await?;
    let axum_status = StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK);
    Ok((axum_status, response_body))
}
