//! Token Harbor weekly allowance provider.
//!
//! Supports both:
//! - API key (`TOKEN_HARBOR_API_KEY` / `TOKENHARBOR_API_KEY` or saved key):
//!   `GET https://tokenharbor.ai/api/cli/free-tier` with `Authorization: Bearer <key>`.
//! - Browser session / manual Cookie header:
//!   `GET https://tokenharbor.ai/api/me/free-tier` with `Cookie: <cookie>`.
//!
//! Both endpoints report the same 7-day rolling window percentages:
//! `plan_used_pct` (Pass weekly allowance) and `used_pct` (free-model allowance),
//! along with `reset_at` / `period_ends_at`.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use reqwest::{
    Client, StatusCode,
    header::{ACCEPT, COOKIE},
};
use serde::Deserialize;
use std::time::Duration;

use crate::browser::cookies::CookieRequestScope;
use crate::browser::session_scan::{BrowserCookieStore, SystemCookieStore};
use crate::core::{
    FetchContext, ManualEmptyCookiePolicy, Provider, ProviderError, ProviderFetchResult,
    ProviderId, ProviderStateKind, RateWindow, SourceMode, UsageSnapshot,
};
use crate::providers::{
    BoundedBodyError, browser_cookie_request_sessions_from, normalize_cookie_header,
    read_bounded_response, resolve_api_key,
};

const DEFAULT_BASE_URL: &str = "https://tokenharbor.ai";
const CLI_ALLOWANCE_PATH: &str = "/api/cli/free-tier";
const WEB_ALLOWANCE_PATH: &str = "/api/me/free-tier";
const CREDENTIAL_TARGET: &str = "codexbar-tokenharbor";
const ENV_KEYS: &[&str] = &["TOKEN_HARBOR_API_KEY", "TOKENHARBOR_API_KEY"];
const COOKIE_SCOPE: CookieRequestScope = CookieRequestScope {
    scan_domain: "tokenharbor.ai",
    host: "tokenharbor.ai",
};
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE_BYTES: usize = 64 * 1024;
const DEFAULT_WINDOW_DAYS: u32 = 7;

const SIGN_IN_URL: &str = "https://tokenharbor.ai/login?next=%2Fdashboard";
const MISSING_CREDENTIAL: &str =
    "Set TOKEN_HARBOR_API_KEY in Settings, or sign in to Token Harbor in your browser.";
const CHECK_KEY: &str = "Check your Token Harbor API key in Settings.";
const RATE_LIMITED: &str = "Token Harbor is rate limiting requests. Try again later.";
const REQUEST_FAILED: &str = "Token Harbor request failed. Try refreshing later.";
const FORMAT_CHANGED: &str = "Token Harbor allowance response format changed.";

#[derive(Debug, Deserialize)]
struct PlanInfo {
    name: Option<String>,
    window_days: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct AllowanceResponse {
    #[serde(default)]
    on_plan: bool,
    plan_name: Option<String>,
    plan: Option<PlanInfo>,
    plan_used_pct: Option<f64>,
    #[serde(default)]
    plan_exhausted: bool,
    used_pct: Option<f64>,
    #[serde(default)]
    exhausted: bool,
    reset_at: Option<String>,
    period_ends_at: Option<String>,
}

pub struct TokenHarborProvider {
    client: Client,
    base_url: String,
}

impl TokenHarborProvider {
    pub fn new() -> Self {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    fn with_base_url(base_url: impl Into<String>) -> Self {
        let client = crate::core::credentialed_http_client_builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .expect("Token Harbor HTTP client configuration is valid");
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
        }
    }

    async fn fetch_via_api_key(
        &self,
        key: &str,
        timeout: Duration,
    ) -> Result<ProviderFetchResult, ProviderError> {
        let url = format!("{}{}", self.base_url, CLI_ALLOWANCE_PATH);
        let response = self
            .client
            .get(&url)
            .timeout(timeout)
            .bearer_auth(key.trim())
            .header(ACCEPT, "application/json")
            .send()
            .await?;
        let status = response.status();
        if status != StatusCode::OK {
            return Err(match status.as_u16() {
                401 | 403 => ProviderError::Other(CHECK_KEY.into()),
                429 => ProviderError::Other(RATE_LIMITED.into()),
                _ => ProviderError::Other(REQUEST_FAILED.into()),
            });
        }
        let body = read_bounded_response(response, MAX_RESPONSE_BYTES)
            .await
            .map_err(map_body_error)?;
        let snapshot = parse_allowance(&body)?;
        Ok(ProviderFetchResult::new(snapshot, "api"))
    }

    async fn fetch_with_cookie(
        &self,
        cookie: &str,
        timeout: Duration,
    ) -> Result<ProviderFetchResult, ProviderError> {
        let url = format!("{}{}", self.base_url, WEB_ALLOWANCE_PATH);
        let response = self
            .client
            .get(&url)
            .timeout(timeout)
            .header(COOKIE, cookie)
            .header(ACCEPT, "application/json")
            .send()
            .await?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(ProviderError::AuthRequired);
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ProviderError::Other(RATE_LIMITED.into()));
        }
        if status != StatusCode::OK {
            return Err(ProviderError::Other(REQUEST_FAILED.into()));
        }
        let body = read_bounded_response(response, MAX_RESPONSE_BYTES)
            .await
            .map_err(map_body_error)?;
        let snapshot = parse_allowance(&body)?;
        Ok(ProviderFetchResult::new(snapshot, "web"))
    }

    async fn fetch_via_web<S: BrowserCookieStore>(
        &self,
        ctx: &FetchContext,
        store: S,
    ) -> Result<ProviderFetchResult, ProviderError> {
        let timeout = Duration::from_secs(ctx.web_timeout.max(1)).min(REQUEST_TIMEOUT);
        if let Some(raw) = ctx.manual_cookie_header.as_deref() {
            let cookie = normalize_cookie_header(raw).ok_or_else(missing_credential)?;
            return self.fetch_with_cookie(&cookie, timeout).await;
        }
        if ctx.manual_cookie_missing {
            return Err(missing_credential());
        }

        let mut sessions = browser_cookie_request_sessions_from(store, ctx, COOKIE_SCOPE);
        let mut rejected = false;
        for header in sessions.by_ref() {
            let Some(cookie) = normalize_cookie_header(&header) else {
                continue;
            };
            match self.fetch_with_cookie(&cookie, timeout).await {
                Err(ProviderError::AuthRequired) => rejected = true,
                result => return result,
            }
        }
        if rejected {
            return Err(missing_credential());
        }
        match sessions.exhaustion_error() {
            ProviderError::NoCookies => Err(missing_credential()),
            error => Err(error),
        }
    }
}

impl Default for TokenHarborProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Provider for TokenHarborProvider {
    fn id(&self) -> ProviderId {
        ProviderId::TokenHarbor
    }

    fn error_state_kind(&self, error: &ProviderError) -> ProviderStateKind {
        match error {
            ProviderError::Other(message) if message == CHECK_KEY => {
                ProviderStateKind::ExpiredSession
            }
            _ => error.state_kind(),
        }
    }

    async fn fetch_usage(&self, ctx: &FetchContext) -> Result<ProviderFetchResult, ProviderError> {
        let timeout = Duration::from_secs(ctx.web_timeout.max(1)).min(REQUEST_TIMEOUT);
        match ctx.source_mode {
            SourceMode::OAuth => {
                let key = resolve_api_key(ctx.api_key.as_deref(), CREDENTIAL_TARGET, ENV_KEYS)
                    .map_err(|_| ProviderError::NotInstalled(CHECK_KEY.into()))?;
                self.fetch_via_api_key(&key, timeout).await
            }
            SourceMode::Web => self.fetch_via_web(ctx, SystemCookieStore).await,
            SourceMode::Auto => {
                if let Ok(key) =
                    resolve_api_key(ctx.api_key.as_deref(), CREDENTIAL_TARGET, ENV_KEYS)
                {
                    return self.fetch_via_api_key(&key, timeout).await;
                }
                self.fetch_via_web(ctx, SystemCookieStore).await
            }
            SourceMode::Cli => Err(ProviderError::UnsupportedSource(ctx.source_mode)),
        }
    }

    fn available_sources(&self) -> Vec<SourceMode> {
        vec![SourceMode::Auto, SourceMode::OAuth, SourceMode::Web]
    }

    fn cookie_source_scopes_session_only(&self) -> bool {
        true
    }

    fn owns_browser_cookie_resolution(&self) -> bool {
        true
    }

    fn cookie_request_scope(&self) -> Option<CookieRequestScope> {
        Some(COOKIE_SCOPE)
    }

    fn manual_empty_cookie_policy(&self) -> ManualEmptyCookiePolicy {
        ManualEmptyCookiePolicy::FailClosedWeb
    }
}

fn map_body_error(error: BoundedBodyError<reqwest::Error>) -> ProviderError {
    match error {
        BoundedBodyError::Read(err) => ProviderError::Network(err),
        BoundedBodyError::TooLarge => ProviderError::Parse(FORMAT_CHANGED.into()),
    }
}

fn missing_credential() -> ProviderError {
    ProviderError::BrowserSignInRequired {
        message: MISSING_CREDENTIAL.into(),
        sign_in_url: SIGN_IN_URL.into(),
    }
}

fn parse_rfc3339(raw: Option<&str>) -> Option<DateTime<Utc>> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

fn valid_pct(value: Option<f64>, exhausted: bool) -> Result<f64, ProviderError> {
    if exhausted {
        return Ok(100.0);
    }
    let pct = value
        .filter(|v| v.is_finite() && *v >= 0.0)
        .ok_or_else(|| ProviderError::Parse(FORMAT_CHANGED.into()))?;
    Ok(pct.clamp(0.0, 100.0))
}

fn parse_allowance(bytes: &[u8]) -> Result<UsageSnapshot, ProviderError> {
    let payload: AllowanceResponse =
        serde_json::from_slice(bytes).map_err(|_| ProviderError::Parse(FORMAT_CHANGED.into()))?;

    let window_days = payload
        .plan
        .as_ref()
        .and_then(|p| p.window_days)
        .filter(|d| *d > 0)
        .unwrap_or(DEFAULT_WINDOW_DAYS);
    let window_minutes = window_days.saturating_mul(24 * 60);

    let resets_at = parse_rfc3339(payload.reset_at.as_deref())
        .or_else(|| parse_rfc3339(payload.period_ends_at.as_deref()));

    let plan_name = payload
        .plan_name
        .as_deref()
        .or_else(|| payload.plan.as_ref().and_then(|p| p.name.as_deref()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let free_pct = valid_pct(payload.used_pct, payload.exhausted)?;

    if payload.on_plan {
        let plan_pct = valid_pct(payload.plan_used_pct, payload.plan_exhausted)?;
        let primary = RateWindow::with_details(plan_pct, Some(window_minutes), resets_at, None);
        let secondary = RateWindow::with_details(free_pct, Some(window_minutes), resets_at, None);
        let mut snapshot = UsageSnapshot::new(primary).with_secondary(secondary);
        if let Some(name) = plan_name {
            snapshot = snapshot.with_login_method(name);
        }
        Ok(snapshot)
    } else {
        let primary = RateWindow::with_details(free_pct, Some(window_minutes), resets_at, None);
        Ok(UsageSnapshot::new(primary).with_login_method("Free"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_allowance_on_plan() {
        let body = br#"{
            "plan_name": "Agent Pass",
            "on_plan": true,
            "plan_used_pct": 27,
            "plan_exhausted": false,
            "used_pct": 12,
            "exhausted": false,
            "activated": true,
            "period_started_at": "2026-12-14T06:01:49.046+00:00",
            "period_ends_at": "2026-12-21T06:01:49.046+00:00",
            "reset_at": "2026-12-21T06:01:49.046+00:00"
        }"#;

        let snapshot = parse_allowance(body).unwrap();
        assert_eq!(snapshot.primary.used_percent, 27.0);
        assert_eq!(snapshot.primary.window_minutes, Some(10_080));
        assert!(snapshot.primary.resets_at.is_some());
        assert_eq!(snapshot.secondary.as_ref().unwrap().used_percent, 12.0);
        assert_eq!(snapshot.login_method.as_deref(), Some("Agent Pass"));
    }

    #[test]
    fn parses_web_me_free_tier_nested_plan() {
        let body = br#"{
            "ok": true,
            "plan": {
                "name": "Agent Pass",
                "window_days": 7
            },
            "on_plan": true,
            "reset_at": "2026-12-21T06:01:49.046+00:00",
            "used_pct": 12,
            "exhausted": false,
            "plan_used_pct": 27,
            "plan_exhausted": false
        }"#;

        let snapshot = parse_allowance(body).unwrap();
        assert_eq!(snapshot.primary.used_percent, 27.0);
        assert_eq!(snapshot.primary.window_minutes, Some(10_080));
        assert_eq!(snapshot.secondary.as_ref().unwrap().used_percent, 12.0);
        assert_eq!(snapshot.login_method.as_deref(), Some("Agent Pass"));
    }

    #[test]
    fn parses_free_only_account_without_plan() {
        let body = br#"{
            "plan_name": null,
            "on_plan": false,
            "plan_used_pct": 0,
            "plan_exhausted": false,
            "used_pct": 45,
            "exhausted": false,
            "reset_at": "2026-12-21T06:01:49.046+00:00"
        }"#;

        let snapshot = parse_allowance(body).unwrap();
        assert_eq!(snapshot.primary.used_percent, 45.0);
        assert!(snapshot.secondary.is_none());
        assert_eq!(snapshot.login_method.as_deref(), Some("Free"));
    }

    #[test]
    fn rejects_malformed_response() {
        assert!(parse_allowance(b"{}").is_err());
        assert!(parse_allowance(b"not json").is_err());
    }
}
