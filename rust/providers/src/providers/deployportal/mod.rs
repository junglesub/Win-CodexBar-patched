//! Deploy Portal (`portal.deploy.com`) remaining credits provider.
//!
//! Browser-session (cookie) provider for `https://ajax-portal.deploy.com`:
//! - `GET /api/profile` gives the default/personal organization ID and email
//!   (falling back to `GET /api/organization` if profile omits org IDs).
//! - `GET /api/organization/{id}/balance` gives the remaining credit balance
//!   in USD (`data.billing_info.balance`).

use async_trait::async_trait;
use reqwest::{
    Client, StatusCode,
    header::{ACCEPT, COOKIE, ORIGIN, REFERER},
};
use serde_json::Value;
use std::time::Duration;

use crate::browser::cookies::CookieRequestScope;
use crate::browser::session_scan::{BrowserCookieStore, SystemCookieStore};
use crate::core::{
    FetchContext, ManualEmptyCookiePolicy, Provider, ProviderDisplayDetail, ProviderError,
    ProviderFetchResult, ProviderId, RateWindow, SourceMode, UsageSnapshot,
};
use crate::providers::{
    BoundedBodyError, browser_cookie_request_sessions_from, format, normalize_cookie_header,
    read_bounded_response,
};

const DEFAULT_BASE_URL: &str = "https://ajax-portal.deploy.com";
const PORTAL_ORIGIN: &str = "https://portal.deploy.com";
const COOKIE_SCOPE: CookieRequestScope = CookieRequestScope {
    scan_domain: "deploy.com",
    host: "ajax-portal.deploy.com",
};
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const SECTION: &str = "Balance";

const SIGN_IN_URL: &str = "https://portal.deploy.com";
const MISSING_CREDENTIAL: &str = "Sign in to portal.deploy.com, then refresh CodexBar.";
const RATE_LIMITED: &str = "Deploy Portal is rate limiting requests. Try again later.";
const REQUEST_FAILED: &str = "Deploy Portal request failed. Try again later.";
const FORMAT_CHANGED: &str = "Deploy Portal balance response format changed.";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Profile {
    org_id: Option<u64>,
    email: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Balance {
    amount_usd: f64,
    payment_model: Option<String>,
}

pub struct DeployPortalProvider {
    client: Client,
    base_url: String,
}

impl DeployPortalProvider {
    pub fn new() -> Self {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    fn with_base_url(base_url: impl Into<String>) -> Self {
        let client = crate::core::credentialed_http_client_builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .expect("Deploy Portal HTTP client configuration is valid");
        Self {
            client,
            base_url: base_url.into().trim_end_matches('/').to_owned(),
        }
    }

    async fn fetch_web<S: BrowserCookieStore>(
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

    async fn fetch_with_cookie(
        &self,
        cookie: &str,
        timeout: Duration,
    ) -> Result<ProviderFetchResult, ProviderError> {
        let profile_body = self
            .get_json(&format!("{}/api/profile", self.base_url), cookie, timeout)
            .await?;
        let profile = parse_profile(&profile_body)?;

        let org_id = match profile.org_id {
            Some(id) => id,
            None => {
                let orgs_body = self
                    .get_json(
                        &format!("{}/api/organization", self.base_url),
                        cookie,
                        timeout,
                    )
                    .await?;
                parse_default_org_id(&orgs_body)?
            }
        };

        let balance_body = self
            .get_json(
                &format!("{}/api/organization/{org_id}/balance", self.base_url),
                cookie,
                timeout,
            )
            .await?;
        let balance = parse_balance(&balance_body)?;
        Ok(build_result(org_id, &profile, &balance))
    }

    async fn get_json(
        &self,
        url: &str,
        cookie: &str,
        timeout: Duration,
    ) -> Result<Value, ProviderError> {
        let response = self
            .client
            .get(url)
            .timeout(timeout)
            .header(COOKIE, cookie)
            .header(ACCEPT, "application/json")
            .header(ORIGIN, PORTAL_ORIGIN)
            .header(REFERER, format!("{PORTAL_ORIGIN}/"))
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
        let bytes = read_bounded_response(response, MAX_RESPONSE_BYTES)
            .await
            .map_err(|error| match error {
                BoundedBodyError::Read(err) => ProviderError::Network(err),
                BoundedBodyError::TooLarge => format_changed(),
            })?;
        serde_json::from_slice(&bytes).map_err(|_| format_changed())
    }
}

impl Default for DeployPortalProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Provider for DeployPortalProvider {
    fn id(&self) -> ProviderId {
        ProviderId::DeployPortal
    }

    async fn fetch_usage(&self, ctx: &FetchContext) -> Result<ProviderFetchResult, ProviderError> {
        match ctx.source_mode {
            SourceMode::Auto | SourceMode::Web => self.fetch_web(ctx, SystemCookieStore).await,
            SourceMode::Cli | SourceMode::OAuth => {
                Err(ProviderError::UnsupportedSource(ctx.source_mode))
            }
        }
    }

    fn available_sources(&self) -> Vec<SourceMode> {
        vec![SourceMode::Auto, SourceMode::Web]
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

fn parse_profile(body: &Value) -> Result<Profile, ProviderError> {
    let data = body
        .get("data")
        .and_then(Value::as_object)
        .ok_or_else(format_changed)?;
    let org_id = data
        .get("default_organization")
        .and_then(|v| v.get("organization_id"))
        .and_then(Value::as_u64)
        .or_else(|| {
            data.get("personal_organization")
                .and_then(|v| v.get("organization_id"))
                .and_then(Value::as_u64)
        });
    let email = data
        .get("email")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(Profile { org_id, email })
}

fn parse_default_org_id(body: &Value) -> Result<u64, ProviderError> {
    let results = body
        .get("data")
        .and_then(|v| v.get("results"))
        .and_then(Value::as_array)
        .ok_or_else(format_changed)?;
    results
        .iter()
        .find(|org| org.get("default").and_then(Value::as_bool) == Some(true))
        .or_else(|| results.first())
        .and_then(|org| org.get("id"))
        .and_then(Value::as_u64)
        .ok_or_else(format_changed)
}

fn parse_balance(body: &Value) -> Result<Balance, ProviderError> {
    let data = body
        .get("data")
        .and_then(Value::as_object)
        .ok_or_else(format_changed)?;
    let raw_balance = data
        .get("billing_info")
        .and_then(|v| v.get("balance"))
        .ok_or_else(format_changed)?;
    let amount_usd = match raw_balance {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|v| v.is_finite())
    .ok_or_else(format_changed)?;

    let payment_model = data
        .get("payment_model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    Ok(Balance {
        amount_usd,
        payment_model,
    })
}

fn build_result(org_id: u64, profile: &Profile, balance: &Balance) -> ProviderFetchResult {
    let formatted = format::usd(balance.amount_usd);
    let primary = RateWindow::informational(formatted.clone())
        .hidden_on_card()
        .with_description_as_detail();
    let login_method = match balance.payment_model.as_deref() {
        Some("credits") | None => "Credits",
        Some(other) => other,
    };
    let mut usage = UsageSnapshot::new(primary).with_login_method(login_method);
    if let Some(email) = profile.email.clone() {
        usage = usage.with_email(email);
    }
    let mut rows = Vec::new();
    if let Some(detail) = ProviderDisplayDetail::new("balance", "Balance", formatted)
        .and_then(|row| row.with_section_title(SECTION))
    {
        rows.push(detail);
    }
    ProviderFetchResult::new(usage, "web")
        .with_display_details(rows)
        .with_account_identity(org_id.to_string())
}

fn missing_credential() -> ProviderError {
    ProviderError::BrowserSignInRequired {
        message: MISSING_CREDENTIAL.into(),
        sign_in_url: SIGN_IN_URL.into(),
    }
}

fn format_changed() -> ProviderError {
    ProviderError::Parse(FORMAT_CHANGED.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_profile_and_balance_snapshot() {
        let profile_json: Value = serde_json::from_str(
            r#"{
                "status_code": 200,
                "message": "success",
                "data": {
                    "id": 1001,
                    "name": "Test User",
                    "email": "user@example.com",
                    "personal_organization": {"organization_id": 2002},
                    "default_organization": {"organization_id": 2002, "permission_level": 6}
                }
            }"#,
        )
        .unwrap();
        let balance_json: Value = serde_json::from_str(
            r#"{
                "status_code": 200,
                "message": "success",
                "data": {
                    "payment_model": "credits",
                    "billing_info": {
                        "balance": "1.2345678900",
                        "recurring": null
                    }
                }
            }"#,
        )
        .unwrap();

        let profile = parse_profile(&profile_json).unwrap();
        assert_eq!(profile.org_id, Some(2002));
        assert_eq!(profile.email.as_deref(), Some("user@example.com"));

        let balance = parse_balance(&balance_json).unwrap();
        assert!((balance.amount_usd - 1.23456789).abs() < 1e-9);

        let result = build_result(2002, &profile, &balance);
        assert_eq!(
            result.usage.primary.reset_description.as_deref(),
            Some("$1.23")
        );
        assert_eq!(
            result.usage.account_email.as_deref(),
            Some("user@example.com")
        );
        assert_eq!(result.display_details.len(), 1);
        assert_eq!(result.display_details[0].value(), "$1.23");
    }

    #[test]
    fn falls_back_to_organization_list_default_entry() {
        let orgs_json: Value = serde_json::from_str(
            r#"{
                "status_code": 200,
                "data": {
                    "results": [
                        {"id": 111, "default": false},
                        {"id": 222, "default": true}
                    ]
                }
            }"#,
        )
        .unwrap();
        assert_eq!(parse_default_org_id(&orgs_json).unwrap(), 222);
    }

    #[test]
    fn rejects_malformed_balance_payload() {
        let bad: Value = serde_json::from_str(r#"{"data": {"billing_info": {}}}"#).unwrap();
        assert!(parse_balance(&bad).is_err());
    }
}
