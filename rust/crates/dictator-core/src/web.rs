use crate::config::ToolsConfig;
use crate::text::truncate_bytes;
use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use reqwest::redirect::Policy;
use reqwest::Client;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use url::Url;

#[derive(Debug, Clone)]
pub struct WebClient {
    max_bytes: usize,
    timeout: Duration,
    allow_private: bool,
    search_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FetchedPage {
    pub final_url: String,
    pub status: u16,
    pub content_type: String,
    pub text: String,
    pub truncated: bool,
}

impl WebClient {
    pub fn from_config(config: &ToolsConfig) -> Self {
        Self {
            max_bytes: config.web_fetch_max_bytes.max(1024),
            timeout: Duration::from_secs(config.web_timeout_secs.max(1)),
            allow_private: config.allow_private_urls,
            search_url: config.web_search_url.clone(),
        }
    }

    pub async fn fetch(&self, raw_url: &str) -> Result<FetchedPage> {
        let mut url = parse_http_url(raw_url)?;
        for _ in 0..=5 {
            let addr = self.resolve_url(&url).await?;
            let host = url
                .host_str()
                .ok_or_else(|| anyhow!("URL has no host"))?
                .to_string();
            let client = Client::builder()
                .timeout(self.timeout)
                .redirect(Policy::none())
                .user_agent(format!("Dictator/{}", env!("CARGO_PKG_VERSION")))
                .resolve(&host, addr)
                .build()
                .context("failed to build HTTP client")?;
            let mut response = client
                .get(url.clone())
                .send()
                .await
                .with_context(|| format!("failed to fetch {url}"))?;
            if response.status().is_redirection() {
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .context("redirect response is missing a valid Location header")?;
                let next = url
                    .join(location)
                    .with_context(|| format!("invalid redirect target `{location}`"))?;
                url = parse_http_url(next.as_str())?;
                continue;
            }

            let status = response.status().as_u16();
            let content_type = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("")
                .to_string();
            let mut buf: Vec<u8> = Vec::new();
            let mut truncated = false;
            while let Some(chunk) = response
                .chunk()
                .await
                .context("failed to read response body")?
            {
                if buf.len() >= self.max_bytes {
                    truncated = true;
                    break;
                }
                let room = self.max_bytes - buf.len();
                if chunk.len() > room {
                    buf.extend_from_slice(&chunk[..room]);
                    truncated = true;
                    break;
                }
                buf.extend_from_slice(&chunk);
            }
            if response
                .content_length()
                .map(|n| n as usize > self.max_bytes)
                .unwrap_or(false)
            {
                truncated = true;
            }
            let mut text = String::from_utf8_lossy(&buf).into_owned();
            if truncated {
                text.push_str("\n…[truncated]");
            }
            return Ok(FetchedPage {
                final_url: url.to_string(),
                status,
                content_type,
                text,
                truncated,
            });
        }
        bail!("too many redirects (maximum 5)")
    }

    async fn resolve_url(&self, url: &Url) -> Result<SocketAddr> {
        let host = url.host_str().context("URL has no host")?;
        let port = url.port_or_known_default().context("URL has no port")?;
        let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
            .await
            .with_context(|| format!("cannot resolve host `{host}`"))?
            .collect();
        if addrs.is_empty() {
            bail!("host `{host}` resolved to no addresses");
        }
        if !self.allow_private && addrs.iter().any(|addr| is_private_ip(addr.ip())) {
            bail!(
                "refusing to fetch private, loopback or link-local address for host `{host}` \
                 (set tools.allow_private_urls=true to override)"
            );
        }
        Ok(addrs[0])
    }

    /// Fetch a page and strip HTML into compact plain text, suitable for model
    /// context. Errors from private addresses are enforced by `fetch`.
    pub async fn fetch_text(&self, url: &str) -> Result<String> {
        let page = self.fetch(url).await?;
        let stripped = strip_html(&page.text);
        let body = truncate_bytes(&stripped, self.max_bytes.min(200_000));
        Ok(format!(
            "URL: {}\nStatus: {}\nContent-Type: {}\n\n{body}",
            page.final_url,
            page.status,
            if page.content_type.is_empty() {
                "unknown"
            } else {
                &page.content_type
            }
        ))
    }

    pub async fn search(&self, query: &str) -> Result<String> {
        let query = query.trim();
        if query.is_empty() {
            bail!("search query must not be empty");
        }
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        let template = self
            .search_url
            .as_deref()
            .unwrap_or("https://html.duckduckgo.com/html/?q={query}");
        let url = if template.contains("{query}") {
            template.replace("{query}", &encoded)
        } else {
            let separator = if template.contains('?') { '&' } else { '?' };
            format!("{template}{separator}q={encoded}")
        };
        let page = self.fetch(&url).await?;
        if !(200..300).contains(&page.status) {
            bail!("search endpoint returned HTTP {}", page.status);
        }
        let results = parse_search_results(&page.text, 8);
        if results.is_empty() {
            let stripped = strip_html(&page.text);
            return Ok(truncate_bytes(
                &format!(
                    "No parsed results (HTTP {}). Page text:\n{stripped}",
                    page.status
                ),
                12_000,
            ));
        }
        let mut out = String::new();
        for (index, (title, link, snippet)) in results.into_iter().enumerate() {
            out.push_str(&format!("{}. {title}\n   {link}\n", index + 1));
            if !snippet.is_empty() {
                out.push_str(&format!("   {snippet}\n"));
            }
        }
        Ok(truncate_bytes(&out, 16_000))
    }
}

fn parse_http_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw.trim()).with_context(|| format!("invalid URL `{raw}`"))?;
    match url.scheme() {
        "http" | "https" => {}
        scheme => bail!("unsupported URL scheme `{scheme}` (only http and https are allowed)"),
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("URLs with embedded credentials are not allowed");
    }
    if url.host_str().is_none() {
        bail!("URL has no host");
    }
    Ok(url)
}

/// Return true for addresses that must not be reached by the web tools unless
/// `tools.allow_private_urls` is explicitly enabled.
pub(crate) fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_private_v4(ip),
        IpAddr::V6(ip) => is_private_v6(ip),
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 0
        || a == 10
        || a == 127
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 0)
        || (a == 192 && b == 168)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && ip.octets()[2] == 100)
        || (a == 203 && b == 0 && ip.octets()[2] == 113)
        || a >= 224
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    if ip.is_unspecified() || ip.is_loopback() {
        return true;
    }
    let seg = ip.segments();
    let first = seg[0];
    let unique_local = (first & 0xfe00) == 0xfc00;
    let link_local = (first & 0xffc0) == 0xfe80;
    let multicast = (first & 0xff00) == 0xff00;
    let documentation = first == 0x2001 && seg[1] == 0x0db8;
    let teredo = first == 0x2001 && seg[1] == 0x0000;
    let six_to_four = first == 0x2002;
    let mapped_private = ip.to_ipv4().map(is_private_v4).unwrap_or(false);
    unique_local
        || link_local
        || multicast
        || documentation
        || teredo
        || six_to_four
        || mapped_private
}

fn cached_regex(slot: &'static std::sync::OnceLock<Regex>, pattern: &str) -> &'static Regex {
    slot.get_or_init(|| Regex::new(pattern).expect("static regex must compile"))
}

fn strip_html(html: &str) -> String {
    static RE_SCRIPT: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_STYLE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_NOSCRIPT: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_TAGS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_WS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_LINES: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();

    let script = cached_regex(&RE_SCRIPT, r"(?is)<script\b[^>]*>.*?</script>");
    let style = cached_regex(&RE_STYLE, r"(?is)<style\b[^>]*>.*?</style>");
    let noscript = cached_regex(&RE_NOSCRIPT, r"(?is)<noscript\b[^>]*>.*?</noscript>");
    let tags = cached_regex(&RE_TAGS, r"(?is)<[^>]+>");
    let whitespace = cached_regex(&RE_WS, r"[ \t\r\f\v]+");
    let lines = cached_regex(&RE_LINES, r"\n\s*\n+");

    let without_blocks = script.replace_all(html, " ");
    let without_blocks = style.replace_all(&without_blocks, " ");
    let without_blocks = noscript.replace_all(&without_blocks, " ");
    let text = tags.replace_all(&without_blocks, " ");
    let normalized = whitespace.replace_all(&text, " ");
    let normalized = lines.replace_all(&normalized, "\n");
    let decoded = decode_entities(normalized.trim());
    truncate_bytes(&decoded, 200_000)
}

fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_search_results(html: &str, limit: usize) -> Vec<(String, String, String)> {
    static RE_ANCHOR: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_HREF: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_CLASS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_TAGS: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_SIMPLE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static RE_SNIPPET: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();

    let anchor = cached_regex(&RE_ANCHOR, r#"(?is)<a\b([^>]*)>(.*?)</a>"#);
    let href = cached_regex(&RE_HREF, r#"(?is)\bhref\s*=\s*["']([^"']+)["']"#);
    let class = cached_regex(&RE_CLASS, r#"(?is)\bclass\s*=\s*["']([^"']*)["']"#);
    let tags = cached_regex(&RE_TAGS, r"(?is)<[^>]+>");
    let mut results = Vec::new();
    for caps in anchor.captures_iter(html) {
        let attrs = &caps[1];
        let is_result = class
            .captures(attrs)
            .map(|c| c[1].contains("result__a"))
            .unwrap_or(false);
        if !is_result {
            continue;
        }
        let Some(link_cap) = href.captures(attrs) else {
            continue;
        };
        let link = decode_entities(&link_cap[1]);
        let title = collapse_ws(&decode_entities(tags.replace_all(&caps[2], " ").trim()));
        if title.is_empty() || link.is_empty() {
            continue;
        }
        results.push((
            title.to_string(),
            normalize_search_link(&link),
            String::new(),
        ));
        if results.len() >= limit {
            break;
        }
    }
    if results.is_empty() {
        // Some custom endpoints return plain links/titles without DDG classes.
        let simple = cached_regex(
            &RE_SIMPLE,
            r#"(?is)<a\b[^>]*href\s*=\s*["'](https?://[^"']+)["'][^>]*>(.*?)</a>"#,
        );
        for caps in simple.captures_iter(html) {
            let title = collapse_ws(&decode_entities(tags.replace_all(&caps[2], " ").trim()));
            let link = decode_entities(&caps[1]);
            if title.len() >= 3 && !link.is_empty() {
                results.push((title.to_string(), link, String::new()));
                if results.len() >= limit {
                    break;
                }
            }
        }
    }
    if results.is_empty() {
        return results;
    }
    // Extract snippets next to result anchors as a best-effort enrichment.
    let snippet = cached_regex(
        &RE_SNIPPET,
        r#"(?is)class\s*=\s*["'][^"']*result__snippet[^"']*["'][^>]*>(.*?)</(?:a|div|span)>"#,
    );
    let snippets: Vec<String> = snippet
        .captures_iter(html)
        .map(|c| collapse_ws(&decode_entities(tags.replace_all(&c[1], " ").trim())))
        .filter(|s| !s.is_empty())
        .collect();
    for (index, item) in results.iter_mut().enumerate() {
        if let Some(text) = snippets.get(index) {
            item.2 = truncate_bytes(text, 400);
        }
    }
    results
}

fn normalize_search_link(link: &str) -> String {
    if let Ok(url) = Url::parse(link) {
        if url.host_str() == Some("duckduckgo.com") && url.path().starts_with("/l/") {
            if let Some((_, target)) = url.query_pairs().find(|(key, _)| key == "uddg") {
                return target.into_owned();
            }
        }
        return url.to_string();
    }
    if link.starts_with("//") {
        if let Ok(url) = Url::parse(&format!("https:{link}")) {
            if let Some((_, target)) = url.query_pairs().find(|(key, _)| key == "uddg") {
                return target.into_owned();
            }
            return url.to_string();
        }
    }
    link.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_private_and_special_addresses() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "::",
            "fc00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
            "2001:db8::1",
        ] {
            let parsed: IpAddr = ip.parse().unwrap();
            assert!(is_private_ip(parsed), "{ip} should be blocked");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "2606:4700:4700::1111"] {
            let parsed: IpAddr = ip.parse().unwrap();
            assert!(!is_private_ip(parsed), "{ip} should be allowed");
        }
    }

    #[test]
    fn rejects_non_http_schemes_and_credentials() {
        assert!(parse_http_url("file:///etc/passwd").is_err());
        assert!(parse_http_url("ftp://example.com/file").is_err());
        assert!(parse_http_url("https://user:pass@example.com/").is_err());
        assert!(parse_http_url("https://example.com/path").is_ok());
    }

    #[test]
    fn parses_duckduckgo_results_and_redirect_links() {
        let html = r##"
          <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fpage&amp;rut=abc">Example <b>Title</b></a>
          <a class="result__snippet" href="#">Snippet <b>here</b></a>
        "##;
        let results = parse_search_results(html, 5);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, "Example Title");
        assert_eq!(results[0].1, "https://example.com/page");
        assert!(results[0].2.contains("Snippet here"));
    }

    #[tokio::test]
    async fn web_client_blocks_localhost_by_default() {
        let cfg = ToolsConfig::default();
        let client = WebClient::from_config(&cfg);
        let err = client.fetch("http://127.0.0.1:9/").await.unwrap_err();
        assert!(err.to_string().contains("private") || err.to_string().contains("loopback"));
        let err = client.fetch("http://localhost:9/").await.unwrap_err();
        assert!(err.to_string().contains("private") || err.to_string().contains("loopback"));
    }
}
