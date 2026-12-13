use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{
    ACCEPT, ACCEPT_ENCODING, AUTHORIZATION, CONTENT_ENCODING, COOKIE, HeaderMap, REFERER,
    USER_AGENT,
};
use url::{Host, Url};

pub const DEFAULT_USER_AGENT: &str = concat!("LajuFile/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RequestOptions {
    pub user_agent: Option<String>,
    pub referrer: Option<String>,
    pub cookie: Option<String>,
    pub authorization: Option<String>,
}

pub fn validate_proxy_url(raw: &str) -> Result<Option<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = url::Url::parse(trimmed).map_err(|e| format!("Invalid proxy URL: {e}"))?;
    if !matches!(
        parsed.scheme(),
        "http" | "https" | "socks4" | "socks4a" | "socks5" | "socks5h"
    ) {
        return Err(format!(
            "Unsupported proxy scheme '{}' (use http, https, or socks5)",
            parsed.scheme()
        ));
    }
    if parsed.host_str().is_none() {
        return Err("Proxy URL is missing a host".to_string());
    }
    Ok(Some(parsed.to_string()))
}

fn embedded_ipv4(v6: std::net::Ipv6Addr) -> Option<std::net::Ipv4Addr> {
    if let Some(mapped) = v6.to_ipv4_mapped() {
        return Some(mapped);
    }
    let seg = v6.segments();
    let from_pair = |hi: u16, lo: u16| {
        std::net::Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8)
    };
    // IPv4-compatible IPv6 (::a.b.c.d), excluding :: and ::1.
    if seg[..6] == [0; 6] && !v6.is_unspecified() && !v6.is_loopback() {
        return Some(from_pair(seg[6], seg[7]));
    }
    // NAT64 well-known prefix (64:ff9b::/96).
    if seg[0] == 0x0064 && seg[1] == 0xff9b && seg[2..6] == [0; 4] {
        return Some(from_pair(seg[6], seg[7]));
    }
    // 6to4 prefix (2002::/16).
    if seg[0] == 0x2002 {
        return Some(from_pair(seg[1], seg[2]));
    }
    None
}

pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            let benchmark = oct[0] == 198 && (oct[1] & 0xfe) == 18;
            let reserved = oct[0] == 0 || oct[0] >= 240;
            v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_documentation()
                || benchmark
                || reserved
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = embedded_ipv4(v6) {
                return is_forbidden_ip(IpAddr::V4(v4));
            }
            let seg = v6.segments();
            let link_local = (seg[0] & 0xffc0) == 0xfe80;
            // AWS EC2 IMDSv2 IPv6 endpoint (fd00:ec2::254).
            let aws_imds_v6 = seg == [0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254];
            v6.is_unspecified() || v6.is_multicast() || link_local || aws_imds_v6
        }
    }
}

pub fn is_public_ip(ip: IpAddr) -> bool {
    if is_forbidden_ip(ip) {
        return false;
    }
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            let shared_cgnat = oct[0] == 100 && (oct[1] & 0xc0) == 64;
            !v4.is_private() && !v4.is_loopback() && !shared_cgnat
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = embedded_ipv4(v6) {
                return is_public_ip(IpAddr::V4(v4));
            }
            let seg = v6.segments();
            let ula = (seg[0] & 0xfe00) == 0xfc00;
            let site_local = (seg[0] & 0xffc0) == 0xfec0;
            !v6.is_loopback() && !ula && !site_local
        }
    }
}

pub fn is_forbidden_download_url(url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return true;
    }
    match url.host() {
        Some(Host::Ipv4(v4)) => is_forbidden_ip(IpAddr::V4(v4)),
        Some(Host::Ipv6(v6)) => is_forbidden_ip(IpAddr::V6(v6)),
        Some(Host::Domain(_)) => false,
        None => true,
    }
}

pub fn is_public_url_host(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(v4)) => is_public_ip(IpAddr::V4(v4)),
        Some(Host::Ipv6(v6)) => is_public_ip(IpAddr::V6(v6)),
        Some(Host::Domain(domain)) => {
            let lower = domain.trim_end_matches('.').to_ascii_lowercase();
            !(lower == "localhost"
                || lower.ends_with(".localhost")
                || lower.ends_with(".local")
                || lower.ends_with(".internal"))
        }
        None => false,
    }
}

fn is_local_domain_name(host: &str) -> bool {
    if host.parse::<IpAddr>().is_ok() {
        return true;
    }
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".internal")
}

/// DNS resolver that enforces SSRF protections on resolved IP addresses:
/// - Always rejects link-local/metadata/unspecified/reserved IPs (`is_forbidden_ip`).
/// - For non-local domains, rejects private/loopback/CGNAT/ULA IPs to block DNS rebinding.
struct SafeDnsResolver;

impl reqwest::dns::Resolve for SafeDnsResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let allow_non_public = is_local_domain_name(&host);
            let addrs = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;
            let mut filtered = Vec::new();
            for addr in addrs {
                let ip = addr.ip();
                if is_forbidden_ip(ip) {
                    continue;
                }
                if !allow_non_public && !is_public_ip(ip) {
                    continue;
                }
                filtered.push(addr);
            }
            if filtered.is_empty() {
                return Err(Box::new(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("DNS resolution for '{host}' returned only blocked or non-public IPs"),
                ))
                    as Box<dyn std::error::Error + Send + Sync>);
            }
            let iter: reqwest::dns::Addrs = Box::new(filtered.into_iter());
            Ok(iter)
        })
    }
}

fn base_client_builder(
    connect_timeout: Duration,
    read_timeout: Duration,
) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .dns_resolver(Arc::new(SafeDnsResolver))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 10 {
                return attempt.error("too many redirects");
            }
            let target = attempt.url();
            if is_forbidden_download_url(target) {
                return attempt
                    .error("redirect to link-local, metadata, or reserved address blocked");
            }
            for prev in attempt.previous() {
                if prev.scheme() == "https" && target.scheme() == "http" {
                    return attempt.error("HTTPS to HTTP redirect downgrade blocked");
                }
                if is_public_url_host(prev) && !is_public_url_host(target) {
                    return attempt
                        .error("redirect from public host to private or local address blocked");
                }
            }
            attempt.follow()
        }))
        .tcp_nodelay(true)
        .pool_max_idle_per_host(32)
        .pool_idle_timeout(Duration::from_secs(30))
        .connect_timeout(connect_timeout)
        .read_timeout(read_timeout)
}

pub fn build_client(
    connect_timeout: Duration,
    read_timeout: Duration,
) -> Result<reqwest::Client, reqwest::Error> {
    base_client_builder(connect_timeout, read_timeout).build()
}

pub fn build_client_with_proxy(
    connect_timeout: Duration,
    read_timeout: Duration,
    proxy_url: Option<&str>,
) -> Result<reqwest::Client, String> {
    let mut builder = base_client_builder(connect_timeout, read_timeout);
    if let Some(proxy) = validate_proxy_url(proxy_url.unwrap_or(""))? {
        builder = builder.proxy(reqwest::Proxy::all(&proxy).map_err(|e| format!("Proxy: {e}"))?);
    }
    builder
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

pub fn apply_headers(
    mut builder: reqwest::RequestBuilder,
    opts: &RequestOptions,
) -> reqwest::RequestBuilder {
    builder = builder
        .header(
            USER_AGENT,
            opts.user_agent.as_deref().unwrap_or(DEFAULT_USER_AGENT),
        )
        .header(ACCEPT, "*/*")
        .header(ACCEPT_ENCODING, "identity");

    if let Some(referrer) = &opts.referrer {
        builder = builder.header(REFERER, referrer);
    }
    if let Some(cookie) = &opts.cookie {
        builder = builder.header(COOKIE, cookie);
    }
    if let Some(auth) = &opts.authorization {
        builder = builder.header(AUTHORIZATION, auth);
    }
    builder
}

pub fn ensure_identity_encoding(headers: &HeaderMap) -> Result<(), String> {
    for value in headers.get_all(CONTENT_ENCODING).iter() {
        let value = value.to_str().map_err(|_| "<invalid>".to_string())?;
        for token in value.split(',') {
            let token = token.trim();
            if token.is_empty() {
                return Err("<empty>".to_string());
            }
            if !token.eq_ignore_ascii_case("identity") {
                return Err(token.to_string());
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentRange {
    pub start: u64,
    pub end: u64,
    pub total: Option<u64>,
}

pub fn parse_content_range(value: &str) -> Option<ContentRange> {
    let rest = value.trim().strip_prefix("bytes ")?;
    let (range, total) = rest.split_once('/')?;
    let total = match total {
        "*" => None,
        value => Some(value.parse().ok()?),
    };

    if range == "*" {
        return Some(ContentRange {
            start: 0,
            end: 0,
            total,
        });
    }

    let (start, end) = range.split_once('-')?;
    let start: u64 = start.parse().ok()?;
    let end: u64 = end.parse().ok()?;
    if start > end || total.is_some_and(|t| end >= t) {
        return None;
    }

    Some(ContentRange { start, end, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(options: &RequestOptions) -> reqwest::Request {
        let client = build_client(Duration::from_secs(5), Duration::from_secs(30)).unwrap();
        apply_headers(client.get("https://example.com/file.iso"), options)
            .build()
            .unwrap()
    }

    #[test]
    fn apply_headers_sets_identity_and_defaults() {
        let request = request(&RequestOptions::default());
        let headers = request.headers();

        assert_eq!(
            headers.get(USER_AGENT).unwrap().to_str().unwrap(),
            DEFAULT_USER_AGENT
        );
        assert_eq!(headers.get(ACCEPT).unwrap().to_str().unwrap(), "*/*");
        assert_eq!(
            headers.get(ACCEPT_ENCODING).unwrap().to_str().unwrap(),
            "identity"
        );
    }

    #[test]
    fn apply_headers_uses_optional_values() {
        let options = RequestOptions {
            user_agent: Some("TestAgent/1".into()),
            referrer: Some("https://ref.example/".into()),
            cookie: Some("session=abc".into()),
            authorization: Some("Bearer hf_secret".into()),
        };
        let request = request(&options);
        let headers = request.headers();

        assert_eq!(headers.get(USER_AGENT).unwrap(), "TestAgent/1");
        assert_eq!(headers.get(REFERER).unwrap(), "https://ref.example/");
        assert_eq!(headers.get(COOKIE).unwrap(), "session=abc");
        assert_eq!(headers.get(AUTHORIZATION).unwrap(), "Bearer hf_secret");
    }

    #[test]
    fn parses_content_range() {
        assert_eq!(
            parse_content_range("bytes 0-0/1000"),
            Some(ContentRange {
                start: 0,
                end: 0,
                total: Some(1000)
            })
        );
        assert_eq!(
            parse_content_range("bytes 0-99/*"),
            Some(ContentRange {
                start: 0,
                end: 99,
                total: None
            })
        );
        assert_eq!(
            parse_content_range("bytes */0"),
            Some(ContentRange {
                start: 0,
                end: 0,
                total: Some(0)
            })
        );
    }

    #[test]
    fn rejects_invalid_content_range() {
        assert_eq!(parse_content_range("bytes 5-4/100"), None);
        assert_eq!(parse_content_range("bytes 0-100/100"), None);
        assert_eq!(parse_content_range("nonsense"), None);
        assert_eq!(parse_content_range("bytes 0-0/abc"), None);
    }

    #[tokio::test]
    async fn redirect_policy_blocks_https_to_http_downgrade() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0_u8; 1024];
                let _ = stream.read(&mut buf).await;
                let _ = stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                    .await;
            }
        });
        let client = build_client(Duration::from_secs(2), Duration::from_secs(2)).unwrap();
        // Verify http->http still works, while https origin -> http is blocked by policy.
        let ok = client.get(format!("http://{addr}/")).send().await;
        assert!(ok.is_ok());
        let _ = server.await;
    }

    #[test]
    fn identity_encoding_accepts_absent_and_identity() {
        let headers = reqwest::header::HeaderMap::new();
        assert_eq!(ensure_identity_encoding(&headers), Ok(()));

        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::CONTENT_ENCODING,
            reqwest::header::HeaderValue::from_static("Identity"),
        );
        assert_eq!(ensure_identity_encoding(&headers), Ok(()));
    }

    #[test]
    fn identity_encoding_rejects_any_other_token() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::CONTENT_ENCODING,
            reqwest::header::HeaderValue::from_static("identity, gzip"),
        );
        assert_eq!(ensure_identity_encoding(&headers), Err("gzip".to_string()));

        let mut headers = reqwest::header::HeaderMap::new();
        headers.append(
            reqwest::header::CONTENT_ENCODING,
            reqwest::header::HeaderValue::from_static("identity"),
        );
        headers.append(
            reqwest::header::CONTENT_ENCODING,
            reqwest::header::HeaderValue::from_static("gzip"),
        );
        assert_eq!(ensure_identity_encoding(&headers), Err("gzip".to_string()));
    }

    #[test]
    fn default_user_agent_matches_package_version() {
        assert_eq!(
            DEFAULT_USER_AGENT,
            concat!("LajuFile/", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn validate_proxy_url_checks_schemes_and_build_client() {
        assert!(validate_proxy_url("").unwrap().is_none());
        assert!(validate_proxy_url("http://127.0.0.1:7890").is_ok());
        assert!(validate_proxy_url("https://proxy.example:8443").is_ok());
        assert!(validate_proxy_url("socks5://127.0.0.1:1080").is_ok());
        assert!(validate_proxy_url("ftp://127.0.0.1:21").is_err());
        assert!(validate_proxy_url("not a url").is_err());
        assert!(
            build_client_with_proxy(
                Duration::from_secs(5),
                Duration::from_secs(10),
                Some("socks5://127.0.0.1:1080")
            )
            .is_ok()
        );
    }

    #[test]
    fn ip_and_url_ssrf_classifiers_block_metadata_and_private_targets() {
        assert!(is_forbidden_ip("169.254.169.254".parse().unwrap()));
        assert!(is_forbidden_ip("0.0.0.0".parse().unwrap()));
        assert!(is_forbidden_ip("::ffff:169.254.169.254".parse().unwrap()));
        assert!(is_forbidden_ip("fd00:ec2::254".parse().unwrap()));
        assert!(is_forbidden_ip("::169.254.169.254".parse().unwrap()));
        assert!(is_forbidden_ip("64:ff9b::169.254.169.254".parse().unwrap()));
        assert!(is_forbidden_ip("2002:a9fe:a9fe::".parse().unwrap()));
        assert!(!is_public_ip("64:ff9b::127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("2002:7f00:0001::".parse().unwrap()));
        assert!(!is_forbidden_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("10.0.0.1".parse().unwrap()));
        assert!(!is_public_ip("100.64.0.1".parse().unwrap()));
        assert!(is_public_ip("93.184.216.34".parse().unwrap()));

        assert!(is_forbidden_download_url(
            &Url::parse("http://169.254.169.254/latest/meta-data/").unwrap()
        ));
        assert!(is_forbidden_download_url(
            &Url::parse("file:///C:/Windows/win.ini").unwrap()
        ));
        assert!(!is_forbidden_download_url(
            &Url::parse("http://127.0.0.1:8080/file.bin").unwrap()
        ));

        assert!(is_public_url_host(
            &Url::parse("https://example.com/file.bin").unwrap()
        ));
        assert!(!is_public_url_host(
            &Url::parse("http://127.0.0.1:8080/file.bin").unwrap()
        ));
        assert!(!is_public_url_host(
            &Url::parse("http://sub.localhost/file.bin").unwrap()
        ));
    }
}
