//! Bounded HTTP retrieval behind `--url` and `:url`.

use std::{env, time::Duration};

use ureq::{
    Proxy, ProxyProtocol, ResponseExt as _,
    http::{Uri, header::CONTENT_TYPE, uri::Scheme},
};

/// The variables the client takes its proxy from, in the order it checks them.
const PROXY_VARS: [&str; 6] =
    ["ALL_PROXY", "all_proxy", "HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"];

/// Limits applied to a fetch.
#[derive(Debug, Clone)]
pub struct FetchConfig {
    /// Deadline for the whole request, body included.
    pub timeout: Duration,
    /// User-Agent header.
    pub user_agent: String,
    /// Largest accepted response body in bytes, after decompression and before charset decoding.
    pub max_size: u64,
}

impl Default for FetchConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            user_agent: format!("scrape-cli/{}", env!("CARGO_PKG_VERSION")),
            max_size: 10 * 1024 * 1024,
        }
    }
}

/// A response body before it is decoded.
#[derive(Debug)]
pub struct Page {
    /// The body, decompressed.
    pub body: Vec<u8>,
    /// The `charset` parameter of the `Content-Type` header, as the server wrote it except that
    /// each non-ASCII byte is U+FFFD.
    pub charset: Option<String>,
    /// Where the body came from, after the redirects. It may carry secrets.
    pub address: Uri,
}

/// Why a fetch failed.
///
/// No message contains the URL, which may carry credentials or tokens. The wrapped transport
/// error is deliberately not a `source`: error chains are printed in full and its text can echo
/// server-controlled data.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// The server answered with a status of 400 or above.
    #[error("HTTP status {0}")]
    Status(u16),
    /// The deadline passed.
    #[error("request timed out")]
    Timeout,
    /// The URL is not an absolute `http` or `https` URL.
    #[error("invalid URL: expected an http:// or https:// address")]
    InvalidUrl,
    /// An `https` address redirected to a plaintext one.
    #[error("refused a redirect from https to a non-https address")]
    InsecureRedirect,
    /// The configured proxy is a SOCKS proxy, which this build cannot use.
    #[error(
        "SOCKS proxies are not supported: unset the proxy variable or add the host to NO_PROXY"
    )]
    SocksProxy,
    /// The proxy variable in effect holds a value the client cannot parse.
    #[error("the proxy in {0} cannot be parsed: correct or unset it, or add the host to NO_PROXY")]
    UnparsableProxy(&'static str),
    /// A redirect of a `NO_PROXY` host, whose next hop might need the unusable proxy.
    #[error(
        "refused a redirect: redirects of a NO_PROXY host are not followed while the configured \
         proxy cannot be used"
    )]
    UnproxiedRedirect,
    /// The body is longer than the limit.
    #[error("response body exceeds {max} bytes")]
    TooLarge {
        /// The limit in bytes.
        max: u64,
    },
    /// The connection or the transfer failed.
    #[error("request failed: {}", describe(.0))]
    Transport(ureq::Error),
}

impl From<ureq::Error> for FetchError {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(code) => Self::Status(code),
            ureq::Error::Timeout(_) => Self::Timeout,
            ureq::Error::BadUri(_) | ureq::Error::Http(_) => Self::InvalidUrl,
            ureq::Error::BodyExceedsLimit(max) => Self::TooLarge { max },
            ureq::Error::RequireHttpsOnly(_) => Self::InsecureRedirect,
            other => Self::Transport(other),
        }
    }
}

/// Only variants whose text cannot echo a URL are spelled out.
fn describe(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Io(e) => e.to_string(),
        ureq::Error::HostNotFound => "host not found".to_string(),
        ureq::Error::ConnectionFailed => "connection failed".to_string(),
        ureq::Error::TooManyRedirects => "too many redirects".to_string(),
        _ => "transport error".to_string(),
    }
}

/// An `https` address stays on `https` through every redirect.
fn agent_config(scheme: &Scheme, timeout: Duration) -> ureq::config::Config {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .https_only(*scheme == Scheme::HTTPS)
        .build()
}

/// Where a request may go under the proxy the client picked up from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// No proxy, or one the client can use: it handles every redirect.
    Client,
    /// Straight to a `NO_PROXY` host next to an unusable proxy, and nowhere else.
    DirectOnly,
}

impl Route {
    /// The client connects directly instead of using a SOCKS proxy, and skips a variable it cannot
    /// parse, so neither case may reach it for a host that is meant to be proxied.
    fn of(proxy: Option<&Proxy>, uri: &Uri) -> Result<Self, FetchError> {
        if let Some(variable) = unparsable_proxy_variable() {
            return if excluded_by_no_proxy(uri) {
                Ok(Self::DirectOnly)
            } else {
                Err(FetchError::UnparsableProxy(variable))
            };
        }

        match proxy {
            None => Ok(Self::Client),
            Some(p) if matches!(p.protocol(), ProxyProtocol::Http | ProxyProtocol::Https) => {
                Ok(Self::Client)
            }
            Some(p) if p.is_no_proxy(uri) => Ok(Self::DirectOnly),
            Some(_) => Err(FetchError::SocksProxy),
        }
    }
}

/// The first non-empty proxy variable, if the client cannot parse it.
fn unparsable_proxy_variable() -> Option<&'static str> {
    let (name, value) = PROXY_VARS.iter().find_map(|&name| {
        env::var_os(name).filter(|value| !value.is_empty()).map(|value| (name, value))
    })?;

    value.to_str().is_none_or(|value| Proxy::new(value).is_err()).then_some(name)
}

/// Whether `NO_PROXY` names the host of `uri`.
///
/// The client keeps the list on a parsed proxy only, so it is matched through a stand-in.
fn excluded_by_no_proxy(uri: &Uri) -> bool {
    let Some(list) = ["NO_PROXY", "no_proxy"].iter().find_map(|name| env::var(name).ok()) else {
        return false;
    };

    list.split(',')
        .fold(Proxy::builder(ProxyProtocol::Http), |proxy, host| proxy.no_proxy(host.trim()))
        .build()
        .is_ok_and(|proxy| proxy.is_no_proxy(uri))
}

/// The last `charset` parameter of a `Content-Type` value.
///
/// Read from the bytes because `ureq`'s `Body::charset` ignores a header with any non-ASCII byte.
fn charset_param(content_type: &[u8]) -> Option<String> {
    // Server text reaches error messages, so nothing non-ASCII may drive the terminal.
    let content_type: String = content_type
        .iter()
        .map(|&b| if b.is_ascii() { char::from(b) } else { char::REPLACEMENT_CHARACTER })
        .collect();
    let (_, params) = content_type.split_once(';')?;

    split_params(params)
        .filter_map(|param| {
            let (name, value) = param.trim().split_once('=')?;
            name.eq_ignore_ascii_case("charset")
                .then(|| value.strip_circumfix('"', '"').map_or_else(|| value.to_owned(), unescape))
        })
        .last()
}

/// The parameters of a header value: split at each `;` outside a quoted string (RFC 9110 5.6.6).
fn split_params(params: &str) -> impl Iterator<Item = &str> {
    /// Where the scan stands within a parameter. Only a value may start a quoted string.
    #[derive(Clone, Copy)]
    enum At {
        Name,
        ValueStart,
        Token,
        Quoted,
        Escaped,
    }

    let mut at = At::Name;
    params.split(move |c| {
        let ends = c == ';' && !matches!(at, At::Quoted | At::Escaped);
        at = match (at, c) {
            _ if ends => At::Name,
            (At::Quoted, '\\') => At::Escaped,
            (At::Quoted, '"') => At::Token,
            (At::ValueStart, '"') | (At::Quoted | At::Escaped, _) => At::Quoted,
            (At::Name, '=') | (At::ValueStart, ' ' | '\t') => At::ValueStart,
            (At::Name, _) => At::Name,
            _ => At::Token,
        };
        ends
    })
}

/// A quoted string without its backslash escapes.
fn unescape(quoted: &str) -> String {
    let mut escaped = false;
    quoted
        .chars()
        .filter(|&c| {
            escaped = !escaped && c == '\\';
            !escaped
        })
        .collect()
}

/// Fetches the body of `url`, leaving it to the caller to decode.
///
/// # Errors
///
/// Returns a [`FetchError`] if the URL is invalid, the request fails or times out, the status is
/// 400 or above, an `https` address redirects away from `https`, the body exceeds
/// `config.max_size`, or the proxy in effect is unparsable or SOCKS and the host is not excluded
/// by `NO_PROXY` or answers with a redirect.
pub fn fetch_url(url: &str, config: &FetchConfig) -> Result<Page, FetchError> {
    let uri: Uri = url.parse().map_err(|_| FetchError::InvalidUrl)?;
    let scheme = uri.scheme().filter(|&s| *s == Scheme::HTTP || *s == Scheme::HTTPS);
    let (Some(scheme), Some(host)) = (scheme, uri.host()) else {
        return Err(FetchError::InvalidUrl);
    };

    // Only the host is logged: userinfo, path and query may be secrets.
    let _span = tracing::debug_span!("fetch_url", host).entered();
    tracing::debug!("fetching");

    let agent_config = agent_config(scheme, config.timeout);
    let route = Route::of(agent_config.proxy(), &uri)?;
    let agent: ureq::Agent = agent_config.into();
    let mut request = agent.get(uri).header("User-Agent", &config.user_agent);
    if route == Route::DirectOnly {
        request = request.config().max_redirects(0).build();
    }
    let mut response = request.call()?;
    if route == Route::DirectOnly && response.status().is_redirection() {
        return Err(FetchError::UnproxiedRedirect);
    }
    let charset =
        response.headers().get(CONTENT_TYPE).and_then(|value| charset_param(value.as_bytes()));
    let address = response.get_uri().clone();
    let body = response.body_mut().with_config().limit(config.max_size).read_to_vec()?;

    Ok(Page { body, charset, address })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;

    #[test]
    fn test_fetch_config_default() {
        let config = FetchConfig::default();
        assert_eq!(config.timeout, Duration::from_secs(30));
        assert_eq!(config.max_size, 10 * 1024 * 1024);
        assert!(config.user_agent.starts_with("scrape-cli/"));
    }

    #[test]
    fn test_invalid_urls_are_rejected_without_echoing_them() {
        for url in ["", "example.com", "ftp://example.com/secret", "http://", "not a url secret"] {
            let error = fetch_url(url, &FetchConfig::default()).unwrap_err();
            assert_matches!(error, FetchError::InvalidUrl, "{url}: {error:?}");
            assert!(!error.to_string().contains("secret"));
        }
    }

    #[test]
    fn test_charset_param_is_the_last_one_unquoted() {
        for (content_type, charset) in [
            ("text/html", None),
            ("charset=koi8-r", None),
            ("text/html; charset =koi8-r", None),
            ("text/html; CharSet=\"koi8-r\"", Some("koi8-r")),
            ("text/html; charset=koi8-r; charset=utf-8; a=b", Some("utf-8")),
            ("text/html; charset=\"", Some("\"")),
            ("text/html; charset=utf-8; a=\"x; charset=koi8-r; y\"", Some("utf-8")),
            ("text/html; a=\"\\\"; charset=koi8-r\"; charset=utf-8", Some("utf-8")),
            ("text/html; a= \"; charset=koi8-r\"", None),
            ("text/html; a=5\"; charset=koi8-r", Some("koi8-r")),
            ("text/html; charset=\"koi8\\-r\"", Some("koi8-r")),
            ("text/html; a=\"x\"; charset=\"koi8-r\"", Some("koi8-r")),
        ] {
            assert_eq!(
                charset_param(content_type.as_bytes()).as_deref(),
                charset,
                "{content_type}"
            );
        }
    }

    #[test]
    fn test_fetch_error_display() {
        assert_eq!(FetchError::Status(404).to_string(), "HTTP status 404");
        assert_eq!(
            FetchError::TooLarge { max: 10_485_760 }.to_string(),
            "response body exceeds 10485760 bytes"
        );
        assert_eq!(
            FetchError::from(ureq::Error::HostNotFound).to_string(),
            "request failed: host not found"
        );
    }

    #[test]
    fn test_https_fetch_refuses_a_plaintext_hop() {
        // ureq applies the check to every hop, so this is what a redirect target runs into.
        let agent: ureq::Agent = agent_config(&Scheme::HTTPS, Duration::from_secs(1)).into();
        let error = FetchError::from(agent.get("http://127.0.0.1:9/secret").call().unwrap_err());

        assert_matches!(error, FetchError::InsecureRedirect, "{error:?}");
        assert!(!error.to_string().contains("secret"));
        assert!(!agent_config(&Scheme::HTTP, Duration::from_secs(1)).https_only());
    }

    #[test]
    fn test_unlisted_errors_hide_their_message() {
        let error = FetchError::from(ureq::Error::ConnectProxyFailed("u:secret@h".into()));
        assert_eq!(error.to_string(), "request failed: transport error");
    }

    #[test]
    fn test_listed_transport_errors_are_spelled_out() {
        for (error, detail) in [
            (ureq::Error::Io(std::io::Error::other("reset by peer")), "reset by peer"),
            (ureq::Error::ConnectionFailed, "connection failed"),
            (ureq::Error::TooManyRedirects, "too many redirects"),
        ] {
            assert_eq!(FetchError::from(error).to_string(), format!("request failed: {detail}"));
        }
    }

    #[test]
    fn test_tls_errors_are_spelled_out() {
        use std::{
            io::{self, Read, Write},
            net::{Shutdown, TcpListener},
        };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut hello = [0_u8; 4096];
            let _ = stream.read(&mut hello).unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
            // Closing with unread bytes would reset the connection before the client reads.
            stream.shutdown(Shutdown::Write).unwrap();
            let _ = io::copy(&mut stream, &mut io::sink());
        });

        // No proxy: one taken from the environment would leave the server waiting in `accept`.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        let error = FetchError::from(agent.get(&url).call().unwrap_err()).to_string();
        drop(agent);
        server.join().unwrap();

        assert!(error.contains("corrupt message"), "{error}");
    }

    #[test]
    fn test_https_urls_are_requested() {
        let config = FetchConfig { timeout: Duration::from_secs(1), ..FetchConfig::default() };

        let error = fetch_url("https://127.0.0.1:9", &config).unwrap_err();

        assert!(!matches!(error, FetchError::InvalidUrl), "{error:?}");
    }
}
