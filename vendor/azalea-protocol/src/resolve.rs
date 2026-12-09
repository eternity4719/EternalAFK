//! Resolve a Minecraft server address into an IP address and port.

use std::{
    net::{IpAddr, SocketAddr},
    sync::LazyLock,
    time::Duration,
};

pub use hickory_resolver::ResolveError;
use hickory_resolver::{
    Name, TokioResolver,
    config::{NameServerConfigGroup, ResolverConfig},
    name_server::TokioConnectionProvider,
};
use tracing::warn;

use crate::address::ServerAddr;

#[doc(hidden)]
#[deprecated(note = "Renamed to ResolveError")]
pub type ResolverError = ResolveError;

static RESOLVER: LazyLock<TokioResolver> = LazyLock::new(|| {
    TokioResolver::builder(TokioConnectionProvider::default())
        .unwrap_or_else(|_| {
            // 永恒挂机改动:读不到系统 DNS 设置(安卓上没有 /etc/resolv.conf)时原版退到 Google DNS,
            // 国内经常连不上;改成阿里、腾讯的公共 DNS,Google 垫底
            warn!("System DNS resolver unavailable; falling back to public DNS.");
            public_builder()
        })
        .build()
});

/// 永恒挂机改动:系统 DNS 查 SRV 没回应时补问的公共 DNS
static PUBLIC_RESOLVER: LazyLock<TokioResolver> = LazyLock::new(|| public_builder().build());

/// 永恒挂机改动:SRV 查询每一路最多等多久
const SRV_TIMEOUT: Duration = Duration::from_secs(3);

/// 永恒挂机改动:阿里、腾讯的公共 DNS,Google 垫底
fn public_builder() -> hickory_resolver::ResolverBuilder<TokioConnectionProvider> {
    let ips = [
        IpAddr::from([223, 5, 5, 5]),
        IpAddr::from([119, 29, 29, 29]),
        IpAddr::from([8, 8, 8, 8]),
    ];
    TokioResolver::builder_with_config(
        ResolverConfig::from_parts(None, Vec::new(), NameServerConfigGroup::from_ips_clear(&ips, 53, true)),
        TokioConnectionProvider::default(),
    )
}

/// Resolve a Minecraft server address into an IP address and port.
///
/// If it's already an IP address, it's returned as-is.
pub async fn resolve_address(mut address: &ServerAddr) -> Result<SocketAddr, ResolveError> {
    let redirect = resolve_srv_redirect(address).await;
    if let Ok(redirect_target) = &redirect {
        address = redirect_target;
    }

    resolve_ip_without_redirects(address).await
}

async fn resolve_ip_without_redirects(address: &ServerAddr) -> Result<SocketAddr, ResolveError> {
    if let Ok(ip) = address.host.parse::<IpAddr>() {
        // no need to do a lookup
        return Ok(SocketAddr::new(ip, address.port));
    }

    // 永恒挂机改动:先走系统的解析(和原版客户端、浏览器一样,系统里配的 DNS、hosts、代理软件都认),
    // 有 IPv4 先用 IPv4;系统解析不出来再用 hickory 自己查
    if let Ok(Ok(addrs)) = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::net::lookup_host((address.host.as_str(), address.port)),
    )
    .await
    {
        let addrs: Vec<SocketAddr> = addrs.collect();
        if let Some(addr) = addrs.iter().find(|a| a.is_ipv4()).or(addrs.first()) {
            return Ok(*addr);
        }
    }

    let name = Name::from_ascii(&address.host)?;
    let lookup_ip = RESOLVER.lookup_ip(name).await?;

    let ip = lookup_ip
        .iter()
        .next()
        .ok_or(hickory_resolver::ResolveError::from(
            "No A/AAAA record found",
        ))?;

    Ok(SocketAddr::new(ip, address.port))
}

async fn resolve_srv_redirect(address: &ServerAddr) -> Result<ServerAddr, ResolveError> {
    if address.port != 25565 {
        return Err(ResolveError::from("Port must be 25565 to do a SRV lookup"));
    }

    // 永恒挂机改动:有的路由器、加速器、代理软件对 SRV 查询不回应,原版一直等到超时
    // (玩家实测每次卡 80 秒再报解析失败,无限重试)。系统 DNS 最多等 3 秒,没回应再问公共 DNS 3 秒,
    // 还不行就当没有 SRV、按填的地址直接连(原版客户端也是这样)
    // 有的代理软件把 53 端口的 DNS 全拦了又不转发 SRV,两路都没回应时再走 HTTPS 问一次(拦不住)
    let query = format!("_minecraft._tcp.{}", address.host);
    let res = match tokio::time::timeout(SRV_TIMEOUT, RESOLVER.srv_lookup(query.clone())).await {
        Ok(Ok(res)) => res,
        // 明确说了没有这条记录,就是没有,不用再问
        Ok(Err(e)) if e.is_no_records_found() => return Err(e),
        _ => match tokio::time::timeout(SRV_TIMEOUT, PUBLIC_RESOLVER.srv_lookup(query.clone())).await {
            Ok(Ok(res)) => res,
            Ok(Err(e)) if e.is_no_records_found() => return Err(e),
            _ => return srv_over_https(&query).await.ok_or(ResolveError::from("SRV lookup timed out")),
        },
    };

    let srv = res
        .iter()
        .next()
        .ok_or(ResolveError::from("No SRV record found"))?;
    Ok(ServerAddr {
        host: srv.target().to_ascii(),
        port: srv.port(),
    })
}

/// 永恒挂机改动:走 HTTPS 问阿里 DNS 的 SRV 记录(JSON 接口,直接用 IP,不用先解析域名)。
/// 回的是 `{"Answer":[{"type":33,"data":"0 5 25566 目标主机."}]}`,取优先级数字最小的一条
#[cfg(feature = "online-mode")]
async fn srv_over_https(query: &str) -> Option<ServerAddr> {
    let client = reqwest::Client::builder().timeout(SRV_TIMEOUT).build().ok()?;
    for server in ["223.5.5.5", "223.6.6.6"] {
        let url = format!("https://{server}/resolve?name={query}&type=SRV");
        let Ok(res) = client.get(&url).send().await else { continue };
        let Ok(text) = res.text().await else { continue };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let best = json["Answer"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["type"].as_u64() == Some(33))
            .filter_map(|a| {
                let mut parts = a["data"].as_str()?.split_whitespace();
                let priority: u16 = parts.next()?.parse().ok()?;
                let _weight = parts.next()?;
                let port: u16 = parts.next()?.parse().ok()?;
                let host = parts.next()?.trim_end_matches('.').to_owned();
                Some((priority, ServerAddr { host, port }))
            })
            .min_by_key(|(priority, _)| *priority);
        if let Some((_, addr)) = best {
            return Some(addr);
        }
        // 明确回了「没有这条记录」就不用再问下一个
        if json["Status"].as_u64() == Some(0) {
            return None;
        }
    }
    None
}

#[cfg(not(feature = "online-mode"))]
async fn srv_over_https(_query: &str) -> Option<ServerAddr> {
    None
}