//! Compile-time environment gate (`Production` vs `Staging`) and fail-closed validation helpers.
//!
//! Production is the default build environment. Staging capabilities (test relay/OIDC hosts,
//! loopback HTTP, and FAA FQT/regression NOTAMs) are only permitted when compiled with
//! `--features staging-env`.

use core::fmt;

/// Active build environment compiled into `flightdeck-notam`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildEnv {
    /// Strict production build (default; rejects staging/test endpoints and FQT NOTAMs).
    Production,
    /// Staging/development build (`--features staging-env`).
    Staging,
}

/// Returns the compile-time [`BuildEnv`] for this binary.
#[must_use]
pub const fn active_build_env() -> BuildEnv {
    if cfg!(feature = "staging-env") {
        BuildEnv::Staging
    } else {
        BuildEnv::Production
    }
}

/// Returns `true` only when compiled with `--features staging-env`.
#[must_use]
pub const fn is_staging_build() -> bool {
    cfg!(feature = "staging-env")
}

/// Reason an endpoint URL or relying party ID was rejected by the environment policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndpointPolicyError {
    /// The supplied URL or host string is empty.
    Empty,
    /// Plaintext or non-HTTP(S) scheme rejected.
    InsecureScheme,
    /// Loopback or `.local` host rejected in production or outside local staging testing.
    LocalOrLoopbackHost,
    /// A staging or test host was supplied to a production policy check.
    StagingHostInProduction,
    /// The string could not be parsed as a valid URL or host.
    InvalidUrl,
}

impl fmt::Display for EndpointPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("endpoint URL or host is empty"),
            Self::InsecureScheme => f.write_str("endpoint URL must use https://"),
            Self::LocalOrLoopbackHost => f.write_str("loopback or local host is not allowed"),
            Self::StagingHostInProduction => {
                f.write_str("staging or test host is rejected in production")
            }
            Self::InvalidUrl => f.write_str("endpoint URL or host is malformed"),
        }
    }
}

impl std::error::Error for EndpointPolicyError {}

const STAGING_EXACT_HOSTS: [&str; 4] = [
    "api-test.sokoly.systems",
    "auth-staging.sokoly.systems",
    "ffspelabs.leidos.com",
    "api-staging.cgifederal-aim.com",
];

fn extract_host(raw: &str) -> Result<String, EndpointPolicyError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(EndpointPolicyError::Empty);
    }
    let after_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return Err(EndpointPolicyError::InvalidUrl);
    }
    let host = if let Some(rest) = authority.strip_prefix('[') {
        let Some((ipv6, _)) = rest.split_once(']') else {
            return Err(EndpointPolicyError::InvalidUrl);
        };
        ipv6
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower.is_empty() || lower.chars().any(char::is_whitespace) {
        return Err(EndpointPolicyError::InvalidUrl);
    }
    Ok(lower)
}

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "::1") || host.ends_with(".local")
}

fn is_staging_or_test_host(host: &str) -> bool {
    if STAGING_EXACT_HOSTS.contains(&host) {
        return true;
    }
    host.split('.').any(|label| {
        matches!(label, "staging" | "test")
            || label.ends_with("-staging")
            || label.ends_with("-test")
    })
}

/// Validates a relay or OIDC endpoint URL against `env`.
///
/// # Errors
///
/// Returns an [`EndpointPolicyError`] if the URL violates scheme or host rules for `env`.
pub fn validate_endpoint_url_for_env(env: BuildEnv, url: &str) -> Result<(), EndpointPolicyError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(EndpointPolicyError::Empty);
    }
    let Some((scheme_raw, _)) = trimmed.split_once("://") else {
        return Err(EndpointPolicyError::InvalidUrl);
    };
    let scheme = scheme_raw.to_ascii_lowercase();
    let host = extract_host(trimmed)?;
    match env {
        BuildEnv::Production => {
            if scheme != "https" {
                return Err(EndpointPolicyError::InsecureScheme);
            }
            if is_loopback_host(&host) {
                return Err(EndpointPolicyError::LocalOrLoopbackHost);
            }
            if is_staging_or_test_host(&host) {
                return Err(EndpointPolicyError::StagingHostInProduction);
            }
            Ok(())
        }
        BuildEnv::Staging => match scheme.as_str() {
            "https" => Ok(()),
            "http" if matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1") => Ok(()),
            _ => Err(EndpointPolicyError::InsecureScheme),
        },
    }
}

/// Validates a WebAuthn relying party ID against `env`.
///
/// # Errors
///
/// Returns an [`EndpointPolicyError`] if the RP ID is empty, malformed, or disallowed in `env`.
pub fn validate_rp_id_for_env(env: BuildEnv, rp_id: &str) -> Result<(), EndpointPolicyError> {
    let trimmed = rp_id.trim();
    if trimmed.is_empty() {
        return Err(EndpointPolicyError::Empty);
    }
    if trimmed.contains("://") || trimmed.contains('/') || trimmed.contains(':') {
        return Err(EndpointPolicyError::InvalidUrl);
    }
    let host = trimmed.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Err(EndpointPolicyError::InvalidUrl);
    }
    if env == BuildEnv::Production {
        if is_loopback_host(&host) {
            return Err(EndpointPolicyError::LocalOrLoopbackHost);
        }
        if is_staging_or_test_host(&host) {
            return Err(EndpointPolicyError::StagingHostInProduction);
        }
    }
    Ok(())
}

/// Returns `true` for unambiguous FAA FQT/staging regression test NOTAMs
/// (`@REGRESSION.COM`, `FQT TFR`, `FQT TEST`, `REGRESSION 2 8 0`, `REGRESSION TEST NOTAM`).
///
/// Must never match legitimate operational test notices such as `GPS TESTING` or `ILS TEST`.
#[must_use]
pub fn is_test_or_regression_notam(notam_id: &str, text: &str, raw_text: &str) -> bool {
    const MARKERS: [&str; 5] = [
        "@REGRESSION.COM",
        "FQT TFR",
        "FQT TEST",
        "REGRESSION 2 8 0",
        "REGRESSION TEST NOTAM",
    ];
    for field in [notam_id, text, raw_text] {
        let up = field.to_ascii_uppercase();
        if MARKERS.iter().any(|marker| up.contains(marker)) {
            return true;
        }
    }
    false
}
