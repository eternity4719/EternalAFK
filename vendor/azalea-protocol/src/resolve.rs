//! Resolve a Minecraft server address into an IP address and port.

use std::{
    net::{IpAddr, SocketAddr},
    sync::LazyLock,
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
            let ips = [
                IpAddr::from([223, 5, 5, 5]),
                IpAddr::from([119, 29, 29, 29]),
                IpAddr::from([8, 8, 8, 8]),
            ];
            TokioResolver::builder_with_config(
                ResolverConfig::from_parts(
                    None,
                    Vec::new(),
                    NameServerConfigGroup::from_ips_clear(&ips, 53, true),
                ),
                TokioConnectionProvider::default(),
            )
        })
        .build()
});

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

    let query = format!("_minecraft._tcp.{}", address.host);
    let res = RESOLVER.srv_lookup(query).await?;

    let srv = res
        .iter()
        .next()
        .ok_or(ResolveError::from("No SRV record found"))?;
    Ok(ServerAddr {
        host: srv.target().to_ascii(),
        port: srv.port(),
    })
}
