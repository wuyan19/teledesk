//! 代理设置解析。
//!
//! TDLib 不读取 Windows 系统代理，因此按以下优先级选择：
//! 1. `config.toml` 的 `[proxy]`（显式配置）；
//! 2. Windows「系统代理」（Clash 等工具的「系统代理」开关会写入此处）；
//! 3. 都不可用时直连。

use serde::{Deserialize, Serialize};

use crate::config::ProxyConfig;

/// 代理类型。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyKind {
    /// HTTP 代理（支持 CONNECT 隧道）。
    #[default]
    Http,
    /// SOCKS5 代理。
    Socks5,
}

impl ProxyKind {
    /// 协议名，用于展示与日志。
    #[must_use]
    pub fn scheme(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Socks5 => "socks5",
        }
    }
}

/// 解析后的代理设置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxySettings {
    /// 代理类型。
    pub kind: ProxyKind,
    /// 代理服务器地址。
    pub server: String,
    /// 代理端口。
    pub port: u16,
    /// 用户名。
    pub username: String,
    /// 密码。
    pub password: String,
}

impl ProxySettings {
    /// 用于设置界面展示；不包含账号密码。
    #[must_use]
    pub fn describe(&self) -> String {
        format!("{}://{}:{}", self.kind.scheme(), self.server, self.port)
    }
}

/// 解析当前应使用的代理。
#[must_use]
pub fn resolve(configured: Option<&ProxyConfig>) -> Option<ProxySettings> {
    if let Some(configured) = configured {
        if configured.server.trim().is_empty() || configured.port == 0 {
            tracing::warn!("[proxy] 缺少有效的 server / port，按直连处理");
            return None;
        }
        return Some(ProxySettings {
            kind: configured.kind,
            server: configured.server.trim().to_owned(),
            port: configured.port,
            username: configured.username.clone().unwrap_or_default(),
            password: configured.password.clone().unwrap_or_default(),
        });
    }
    system_proxy()
}

#[cfg(windows)]
fn system_proxy() -> Option<ProxySettings> {
    let key = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    if key.get_u32("ProxyEnable").ok()? == 0 {
        return None;
    }
    let server = key.get_string("ProxyServer").ok()?;
    parse_proxy_server(&server)
}

#[cfg(not(windows))]
fn system_proxy() -> Option<ProxySettings> {
    None
}

/// 解析 Windows `ProxyServer` 值：支持 `host:port` 与 `http=...;https=...;socks=...`。
fn parse_proxy_server(value: &str) -> Option<ProxySettings> {
    let mut http = None;
    let mut socks = None;
    let mut plain = None;
    for part in value.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match part.split_once('=') {
            Some((scheme, address)) => {
                let address = address.trim();
                let scheme = scheme.trim();
                if scheme.eq_ignore_ascii_case("socks") || scheme.eq_ignore_ascii_case("socks5") {
                    socks = Some(address);
                } else if scheme.eq_ignore_ascii_case("http")
                    || scheme.eq_ignore_ascii_case("https")
                {
                    http = Some(address);
                }
            }
            None => plain = Some(part),
        }
    }
    let (kind, address) = match (http, socks, plain) {
        (Some(address), _, _) => (ProxyKind::Http, address),
        (_, Some(address), _) => (ProxyKind::Socks5, address),
        (_, _, Some(address)) => (ProxyKind::Http, address),
        _ => return None,
    };
    let (server, port) = split_host_port(address)?;
    Some(ProxySettings {
        kind,
        server,
        port,
        username: String::new(),
        password: String::new(),
    })
}

/// 拆分 `host:port`，兼容带协议前缀与 IPv6 方括号的写法。
fn split_host_port(address: &str) -> Option<(String, u16)> {
    let address = address.trim();
    let address = address
        .strip_prefix("http://")
        .or_else(|| address.strip_prefix("https://"))
        .or_else(|| address.strip_prefix("socks5://"))
        .or_else(|| address.strip_prefix("socks://"))
        .unwrap_or(address);
    let (host, port) = address.rsplit_once(':')?;
    let port = port.trim().parse::<u16>().ok()?;
    let host = host
        .trim()
        .trim_matches(|character| character == '[' || character == ']');
    if host.is_empty() || port == 0 {
        return None;
    }
    Some((host.to_owned(), port))
}

#[cfg(test)]
mod tests {
    use super::{ProxyKind, parse_proxy_server};

    #[test]
    fn parses_plain_host_port() {
        let proxy = parse_proxy_server("127.0.0.1:7890").expect("应能解析 host:port");
        assert_eq!(proxy.kind, ProxyKind::Http);
        assert_eq!(proxy.server, "127.0.0.1");
        assert_eq!(proxy.port, 7890);
    }

    #[test]
    fn prefers_http_in_protocol_list() {
        let proxy =
            parse_proxy_server("socks=127.0.0.1:7891;http=127.0.0.1:7890").expect("应能解析列表");
        assert_eq!(proxy.kind, ProxyKind::Http);
        assert_eq!(proxy.port, 7890);
    }

    #[test]
    fn parses_socks_only() {
        let proxy = parse_proxy_server("socks=127.0.0.1:7891").expect("应能解析 SOCKS");
        assert_eq!(proxy.kind, ProxyKind::Socks5);
        assert_eq!(proxy.port, 7891);
    }

    #[test]
    fn rejects_invalid_values() {
        assert!(parse_proxy_server("").is_none());
        assert!(parse_proxy_server("127.0.0.1").is_none());
        assert!(parse_proxy_server("127.0.0.1:0").is_none());
    }
}
