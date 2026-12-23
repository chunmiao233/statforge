use std::{fmt, io};
const REDACTED: &str = "[REDACTED]";
const REDACTION_MARKERS: &str = "bearer \0basic \0authorization: \0authorization=\0access_token=\0token=\0api_key=\0apikey=\0secret=";
const GITHUB_TOKEN_PREFIXES: &str = "ghp_\0gho_\0ghu_\0ghs_\0ghr_\0github_pat_";
macro_rules! define_errors {
    ($($variant:ident $(=> $ctor:ident)?, $code:literal, $exit:expr, $remedy:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
        pub enum ErrorCode { $(#[error($code)] $variant,)* }
        impl ErrorCode {
            pub const fn as_str(self) -> &'static str { match self { $(Self::$variant => $code,)* } }
            pub const fn exit_code(self) -> i32 { match self { $(Self::$variant => $exit,)* } }
            pub const fn remedy(self) -> &'static str { match self { $(Self::$variant => $remedy,)* } }
        }
        impl From<ErrorCode> for StatforgeError {
            fn from(code: ErrorCode) -> Self { Self::new(code) }
        }
        impl StatforgeError {
            $(
                $(pub fn $ctor(detail: impl AsRef<str>) -> Self { Self::with_detail(ErrorCode::$variant, detail) })*
            )*
        }
    };
}
define_errors! {
    Args => args, "ARGS", 2, "Check the command syntax and run `statforge --help`.";
    Io => io, "IO", 1, "Check the output path and permissions, then retry.";
    Svg => svg, "SVG", 1, "Check the input text and selected options, then retry.";
    NotFound => not_found, "NOT_FOUND", 3, "Check the GitHub user or repository name and retry.";
    RateLimit, "RATE_LIMIT", 4, "Wait until the GitHub rate limit resets or set a token, then retry.";
    Network => network, "NETWORK", 5, "Cannot reach api.github.com directly. Check DNS and outbound HTTPS access, or set HTTPS_PROXY if required.";
    Auth => auth, "AUTH", 5, "Check the token in the configured environment variable and retry.";
    ApiForbidden => api_forbidden, "API_FORBIDDEN", 5, "Check token permissions or resource visibility, then retry.";
    ApiError, "API_ERROR", 5, "GitHub returned an unexpected HTTP status. Check the requested resource or GitHub service status.";
    ApiResponse => api_response, "API_RESPONSE", 5, "GitHub returned an invalid response; retry later.";
}
#[derive(Clone, PartialEq, Eq, thiserror::Error)]
#[error("{1}")]
pub struct StatforgeError(ErrorCode, String, Option<String>);
impl StatforgeError {
    pub fn new(code: ErrorCode) -> Self {
        let message = format!("ERROR {} {}", code.as_str(), code.remedy());
        Self(code, message, None)
    }
    pub fn with_detail(code: ErrorCode, detail: impl AsRef<str>) -> Self {
        let detail = clean_optional(Some(detail.as_ref().to_owned()));
        match (code, detail) {
            (ErrorCode::Args, Some(detail)) => {
                let hint = if detail.to_ascii_lowercase().contains("--help") {
                    ""
                } else {
                    "; run `statforge --help` for usage."
                };
                Self(code, format!("ERROR ARGS {detail}{hint}"), None)
            }
            (_, detail) => Self(
                code,
                format!("ERROR {} {}", code.as_str(), code.remedy()),
                detail,
            ),
        }
    }
    pub fn args_message(detail: impl AsRef<str>) -> Self {
        let message = format!("ERROR ARGS {}", sanitize_detail(detail.as_ref(), None));
        Self(ErrorCode::Args, message, None)
    }
    pub fn invalid_theme(value: &str, command: Option<&str>) -> Self {
        let value = sanitize_detail(value, None);
        let message = command.map_or_else(
            || {
                format!(
                    "Invalid theme '{value}'. Try 'github_dark' or run 'statforge --help'."
                )
            },
            |command| {
                format!(
                    "Invalid value '{value}' for '--theme <NAME>'. Try 'github_dark' or run 'statforge {command} --help'."
                )
            },
        );
        Self::args_message(message)
    }
    pub fn http_status(code: ErrorCode, status: u16, reset_utc: Option<String>) -> Self {
        let reset = clean_optional(reset_utc);
        let advice = match (code, reset) {
            (ErrorCode::RateLimit, Some(raw)) => format!(
                "Wait until {} or set a token, then retry.",
                format_utc_suffix(&raw)
            ),
            _ => code.remedy().to_owned(),
        };
        let message = format!(
            "ERROR {} GitHub returned HTTP {status}. {advice}",
            code.as_str()
        );
        Self(code, message, None)
    }
    pub fn network_remedy(remedy: impl AsRef<str>) -> Self {
        let message = format!("ERROR NETWORK {}", remedy.as_ref());
        Self(ErrorCode::Network, message, None)
    }
    pub fn rate_limit_from_unix(reset_unix: Option<u64>) -> Self {
        Self::rate_limit(reset_unix.map(unix_timestamp_to_utc))
    }
    pub fn rate_limit(reset_utc: Option<String>) -> Self {
        Self::rate_limit_with_detail(reset_utc, "")
    }
    pub fn api_error(status: u16) -> Self {
        let advice = match status {
            300..=399 => "Check for an unexpected redirect.",
            400..=499 => "Check the requested resource.",
            _ => "Check GitHub service status.",
        };
        let message = format!("ERROR API_ERROR GitHub returned HTTP {status}. {advice}");
        Self(ErrorCode::ApiError, message, None)
    }
    pub fn api_error_with_detail(status: u16, detail: impl AsRef<str>) -> Self {
        let mut error = Self::api_error(status);
        error.2 = clean_optional(Some(detail.as_ref().to_owned()));
        error
    }
    pub fn code(&self) -> ErrorCode {
        self.0
    }
    pub fn exit_code(&self) -> i32 {
        self.0.exit_code()
    }
    pub fn rate_limit_with_detail(reset_utc: Option<String>, detail: impl AsRef<str>) -> Self {
        let message = clean_optional(reset_utc)
            .map(|raw| {
                format!(
                    "ERROR RATE_LIMIT Wait until {} or set a token, then retry.",
                    format_utc_suffix(&raw)
                )
            })
            .unwrap_or_else(|| {
                format!(
                    "ERROR {} {}",
                    ErrorCode::RateLimit.as_str(),
                    ErrorCode::RateLimit.remedy()
                )
            });
        let detail = clean_optional(Some(detail.as_ref().to_owned()));
        Self(ErrorCode::RateLimit, message, detail)
    }
    pub fn render_with_secret(&self, secret: Option<&str>) -> String {
        let mut output = redact_text(&self.1, secret);
        let detail = sanitized_opt(self.2.as_deref(), secret);
        if self.0 != ErrorCode::Args && !detail.is_empty() {
            output.push('\n');
            output.push_str(&detail);
        }
        output
    }
}
impl fmt::Debug for StatforgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StatforgeError({:?}, <redacted>)", self.0.as_str())
    }
}
impl From<io::Error> for StatforgeError {
    fn from(error: io::Error) -> Self {
        Self::io(format!("I/O error: {error}"))
    }
}
impl From<serde_json::Error> for StatforgeError {
    fn from(error: serde_json::Error) -> Self {
        Self::api_response(format!(
            "invalid JSON at {}:{}",
            error.line(),
            error.column()
        ))
    }
}
pub type Error = StatforgeError;
pub type Result<T> = std::result::Result<T, StatforgeError>;
#[derive(Clone, PartialEq, Eq)]
pub enum Warning {
    Truncated,
    UnsupportedMetric(Option<String>),
    AnonymousRateLimit {
        remaining: u32,
        reset_utc: Option<String>,
    },
}
impl Warning {
    pub fn truncated() -> Self {
        Self::Truncated
    }
    pub fn unsupported_metric(metric: impl Into<String>) -> Self {
        Self::UnsupportedMetric(clean_optional(Some(metric.into())))
    }
    pub fn anonymous_rate_limit(remaining: u32, reset_utc: Option<String>) -> Self {
        Self::AnonymousRateLimit {
            remaining,
            reset_utc: clean_optional(reset_utc),
        }
    }
    pub fn render_with_secret(&self, secret: Option<&str>) -> String {
        match self {
            Self::Truncated => "WARN TRUNCATED".to_owned(),
            Self::UnsupportedMetric(metric) => format!(
                "WARN UNSUPPORTED_METRIC {}",
                sanitized_opt(metric.as_deref(), secret)
            )
            .trim_end()
            .to_owned(),
            Self::AnonymousRateLimit {
                remaining,
                reset_utc,
            } => {
                let reset = format_utc_suffix(&sanitized_opt(reset_utc.as_deref(), secret));
                let suffix = if reset.is_empty() {
                    String::new()
                } else {
                    format!("; reset {reset}")
                };
                format!("WARN RATE_LIMIT anonymous remaining {remaining}{suffix}")
            }
        }
    }
}
impl fmt::Debug for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Warning")
    }
}
fn sanitized_opt(value: Option<&str>, secret: Option<&str>) -> String {
    value
        .map(|v| sanitize_detail(v, secret))
        .unwrap_or_default()
}
pub fn sanitize_detail(input: &str, secret: Option<&str>) -> String {
    redact_text(&input.replace(|c: char| c.is_control(), " "), secret)
        .trim()
        .to_owned()
}
pub fn redact_text(input: &str, secret: Option<&str>) -> String {
    let marker_value = |c: char| !(c.is_whitespace() || "&,;\"')][<".contains(c));
    let token_value = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
    let mut out = input.to_owned();
    if let Some(secret) = secret.map(str::trim).filter(|s| !s.is_empty()) {
        out = out.replace(secret, REDACTED);
    }
    for marker in REDACTION_MARKERS.split('\0') {
        out = redact_ci(&out, marker, true, marker_value);
    }
    for prefix in GITHUB_TOKEN_PREFIXES.split('\0') {
        out = redact_ci(&out, prefix, false, token_value);
    }
    out
}
fn redact_ci(input: &str, needle: &str, keep: bool, test: impl Fn(char) -> bool) -> String {
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(pos) = lower[cursor..].find(needle) {
        let start = cursor + pos + needle.len();
        let end = start
            + input[start..]
                .find(|c| !test(c))
                .unwrap_or(input.len() - start);
        let cut = if keep || end == start {
            start
        } else {
            start - needle.len()
        };
        out.push_str(&input[cursor..cut]);
        if end > start {
            out.push_str(REDACTED);
        }
        cursor = end;
    }
    out.push_str(&input[cursor..]);
    out
}
fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|v| sanitize_detail(&v, None))
        .filter(|v| !v.is_empty())
}
fn format_utc_suffix(value: &str) -> String {
    let value = value.trim();
    if !value.is_empty() && !value.to_ascii_lowercase().ends_with("utc") {
        format!("{value} UTC")
    } else {
        value.to_owned()
    }
}
pub fn unix_timestamp_to_utc(seconds: u64) -> String {
    let days = i64::try_from(seconds / 86_400)
        .unwrap_or(i64::MAX / 2)
        .min(i64::MAX / 2);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (month, day) = ((mp + 2) % 12 + 1, doy - (153 * mp + 2) / 5 + 1);
    let (year, hour, minute, second) = (
        yoe + era * 400 + (month <= 2) as i64,
        seconds % 86_400 / 3_600,
        seconds % 3_600 / 60,
        seconds % 60,
    );
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC")
}
