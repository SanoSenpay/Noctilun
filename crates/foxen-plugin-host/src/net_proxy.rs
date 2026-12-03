use crate::permissions::PermissionGuard;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

const MAX_REDIRECTS: usize = 5;
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024; // 8 MB per plugin API fetch

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyFetchRequest {
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub body: Option<String>,
}

fn default_method() -> String {
    "GET".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyFetchResponse {
    pub status: u16,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: String,
}

/// Returns true if the IP address belongs to loopback, private, link-local,
/// CGNAT, multicast, or reserved internal address space (SSRF protection).
pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_ipv4(v4),
        IpAddr::V6(v6) => is_forbidden_ipv6(v6),
    }
}

fn is_forbidden_ipv4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_loopback()          // 127.0.0.0/8
        || ip.is_private()    // 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16
        || ip.is_link_local() // 169.254.0.0/16 (AWS/GCP metadata)
        || ip.is_broadcast()  // 255.255.255.255
        || ip.is_unspecified()// 0.0.0.0
        || ip.is_multicast()  // 224.0.0.0/4
        || o[0] == 0          // 0.0.0.0/8
        || (o[0] == 100 && (o[1] & 0b1100_0000) == 64) // 100.64.0.0/10 (CGNAT)
        || (o[0] == 192 && o[1] == 0 && o[2] == 0)     // 192.0.0.0/24
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // 198.18.0.0/15 benchmark
        || o[0] >= 240        // 240.0.0.0/4 reserved
}

fn is_forbidden_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(mapped_v4) = ip.to_ipv4_mapped() {
        return is_forbidden_ipv4(mapped_v4);
    }
    let segs = ip.segments();
    ip.is_loopback()           // ::1
        || ip.is_unspecified() // ::
        || ip.is_multicast()   // ff00::/8
        || (segs[0] & 0xfe00) == 0xfc00 // fc00::/7 Unique Local (ULA)
        || (segs[0] & 0xffc0) == 0xfe80 // fe80::/10 Link-Local
}

fn is_sensitive_header(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "cookie"
            | "set-cookie"
            | "authorization"
            | "proxy-authorization"
            | "x-csrf-token"
            | "csrf-token"
            | "host"
            | "origin"
            | "referer"
    )
}

pub fn validate_url_syntax(url: &str) -> anyhow::Result<reqwest::Url> {
    let parsed = reqwest::Url::parse(url)
        .map_err(|e| anyhow::anyhow!("Invalid URL '{}': {}", url, e))?;

    if parsed.scheme() != "https" {
        anyhow::bail!("SSRFGuard: only https:// scheme is permitted");
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("SSRFGuard: URL must have a valid host"))?
        .to_ascii_lowercase();

    if host == "localhost"
        || host.ends_with(".localhost")
        || host == "funpay.com"
        || host.ends_with(".funpay.com")
    {
        anyhow::bail!("SSRFGuard: access to '{}' is forbidden", host);
    }

    if let Ok(ip) = host.trim_matches(|c| c == '[' || c == ']').parse::<IpAddr>() {
        if is_forbidden_ip(ip) {
            anyhow::bail!("SSRFGuard: access to private/loopback IP '{}' is forbidden", ip);
        }
    }

    Ok(parsed)
}

pub struct NetProxy {
    client: reqwest::Client,
}

impl Default for NetProxy {
    fn default() -> Self {
        Self::new()
    }
}

impl NetProxy {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .user_agent("Noctilun-Plugin-Proxy/2.0")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }

    async fn verify_dns_safe(url: &reqwest::Url) -> anyhow::Result<(String, Vec<std::net::SocketAddr>)> {
        let host = url
            .host_str()
            .ok_or_else(|| anyhow::anyhow!("Missing host"))?
            .to_string();
        let port = url.port_or_known_default().unwrap_or(443);

        let addrs = tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|e| anyhow::anyhow!("DNS lookup failed for '{}': {}", host, e))?;

        let mut verified = Vec::new();
        for addr in addrs {
            if is_forbidden_ip(addr.ip()) {
                anyhow::bail!(
                    "SSRFGuard: host '{}' resolved to forbidden IP {}",
                    host,
                    addr.ip()
                );
            }
            verified.push(addr);
        }
        if verified.is_empty() {
            anyhow::bail!("SSRFGuard: host '{}' returned no DNS records", host);
        }
        Ok((host, verified))
    }

    fn build_pinned_client(
        &self,
        host: &str,
        addrs: &[std::net::SocketAddr],
    ) -> anyhow::Result<reqwest::Client> {
        let _ = &self.client;
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .user_agent("Noctilun-Plugin-Proxy/2.0")
            .resolve_to_addrs(host, addrs)
            .build()
            .map_err(|e| anyhow::anyhow!("Failed to build pinned HTTP client: {}", e))
    }

    pub async fn fetch(
        &self,
        guard: &PermissionGuard,
        req: ProxyFetchRequest,
    ) -> anyhow::Result<ProxyFetchResponse> {
        let method = reqwest::Method::from_bytes(req.method.trim().to_ascii_uppercase().as_bytes())
            .map_err(|_| anyhow::anyhow!("Invalid HTTP method: {}", req.method))?;

        let mut current_url = validate_url_syntax(&req.url)?;
        guard.check_network(current_url.as_str())?;
        let (mut pinned_host, mut pinned_addrs) = Self::verify_dns_safe(&current_url).await?;

        for hop in 0..=MAX_REDIRECTS {
            let client = self.build_pinned_client(&pinned_host, &pinned_addrs)?;
            let mut builder = client.request(method.clone(), current_url.clone());
            for (k, v) in &req.headers {
                if !is_sensitive_header(k) {
                    builder = builder.header(k.as_str(), v.as_str());
                }
            }
            if hop == 0 {
                if let Some(body) = &req.body {
                    builder = builder.body(body.clone());
                }
            }

            let resp = builder.send().await?;
            let status = resp.status();

            if status.is_redirection() {
                if hop == MAX_REDIRECTS {
                    anyhow::bail!("Too many redirects (max {})", MAX_REDIRECTS);
                }
                let loc = resp
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| anyhow::anyhow!("Redirect missing Location header"))?;

                let next_url = current_url.join(loc)?;
                validate_url_syntax(next_url.as_str())?;
                guard.check_network(next_url.as_str())?;
                let (next_host, next_addrs) = Self::verify_dns_safe(&next_url).await?;
                pinned_host = next_host;
                pinned_addrs = next_addrs;
                current_url = next_url;
                continue;
            }

            let mut resp_headers = HashMap::new();
            for (name, val) in resp.headers() {
                if !is_sensitive_header(name.as_str()) {
                    if let Ok(s) = val.to_str() {
                        resp_headers.insert(name.to_string(), s.to_string());
                    }
                }
            }

            let bytes = resp.bytes().await?;
            if bytes.len() > MAX_RESPONSE_BYTES {
                anyhow::bail!(
                    "Plugin response exceeded max limit of {} bytes",
                    MAX_RESPONSE_BYTES
                );
            }

            let body = String::from_utf8_lossy(&bytes).to_string();
            return Ok(ProxyFetchResponse {
                status: status.as_u16(),
                url: current_url.to_string(),
                headers: resp_headers,
                body,
            });
        }

        anyhow::bail!("Redirect loop exceeded")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ssrf_forbidden_ips() {
        assert!(is_forbidden_ip("127.0.0.1".parse().unwrap()));
        assert!(is_forbidden_ip("10.0.0.5".parse().unwrap()));
        assert!(is_forbidden_ip("172.16.0.1".parse().unwrap()));
        assert!(is_forbidden_ip("192.168.1.1".parse().unwrap()));
        assert!(is_forbidden_ip("169.254.169.254".parse().unwrap()));
        assert!(is_forbidden_ip("100.64.0.1".parse().unwrap()));
        assert!(is_forbidden_ip("0.0.0.0".parse().unwrap()));
        assert!(is_forbidden_ip("::1".parse().unwrap()));
        assert!(is_forbidden_ip("fe80::1".parse().unwrap()));
        assert!(is_forbidden_ip("fc00::1".parse().unwrap()));
        assert!(is_forbidden_ip("::ffff:127.0.0.1".parse().unwrap()));

        // Public IPs should be allowed
        assert!(!is_forbidden_ip("1.1.1.1".parse().unwrap()));
        assert!(!is_forbidden_ip("8.8.8.8".parse().unwrap()));
        assert!(!is_forbidden_ip("104.21.45.12".parse().unwrap()));
    }

    #[test]
    fn test_validate_url_syntax_blocks_unsafe() {
        assert!(validate_url_syntax("http://api.anilibria.tv/v3").is_err());
        assert!(validate_url_syntax("file:///C:/Windows/win.ini").is_err());
        assert!(validate_url_syntax("https://localhost:11434/api/tags").is_err());
        assert!(validate_url_syntax("https://127.0.0.1/admin").is_err());
        assert!(validate_url_syntax("https://169.254.169.254/latest/meta-data/").is_err());
        assert!(validate_url_syntax("https://funpay.com/lots/").is_err());
        assert!(validate_url_syntax("https://sub.funpay.com/chat/").is_err());

        assert!(validate_url_syntax("https://api.anilibria.tv/v3/title/updates").is_ok());
    }
}
