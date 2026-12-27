//! Requests to addresses that a note or an agent gives.

use anyhow::{Context, Result, bail};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{Client, Url, redirect};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

const MAX_REDIRECTS: usize = 5;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(60);

/// Pages load without a click, so a note must not be able to reach the router or a local server.
struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if found.is_empty() {
                return Err("adresse locale ou introuvable".into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            let shared = a == 100 && (64..128).contains(&b);
            !(a == 0 || shared || ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_broadcast() || ip.is_multicast())
        }
        IpAddr::V6(ip) => {
            !(ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || ip.is_unique_local() || ip.is_unicast_link_local())
        }
    }
}

/// The resolver never sees a host written as an IP address, so it is checked here.
pub fn is_public_page(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    matches!(url.scheme(), "http" | "https") && host.parse().map_or(true, is_public)
}

/// A client that only reaches the public internet, redirections included.
pub fn public_client(user_agent: &str, timeout: Duration) -> reqwest::Result<Client> {
    Client::builder()
        .user_agent(user_agent)
        .timeout(timeout)
        .dns_resolver(Arc::new(PublicResolver))
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > MAX_REDIRECTS || !is_public_page(attempt.url()) {
                attempt.error("redirection refusée")
            } else {
                attempt.follow()
            }
        }))
        .build()
}

/// Downloads a public file, and stops as soon as it goes over `max` bytes.
pub async fn download(url: &str, max: usize) -> Result<Vec<u8>> {
    let url = Url::parse(url).context("adresse invalide")?;
    if !is_public_page(&url) {
        bail!("seules les adresses web publiques sont acceptées");
    }
    let client = public_client(concat!("Brain/", env!("CARGO_PKG_VERSION")), DOWNLOAD_TIMEOUT)?;
    let mut response = client.get(url).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > max {
            bail!("fichier trop lourd : {} Mo maximum", max / 1024 / 1024);
        }
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_addresses_have_no_preview() {
        let allowed = |url: &str| is_public_page(&Url::parse(url).unwrap());
        for url in [
            "http://127.0.0.1:8080/",
            "http://2130706433/",
            "http://192.168.1.1/reboot",
            "http://169.254.169.254/",
            "http://100.64.0.1/",
            "http://[::1]/",
            "http://[::ffff:10.0.0.1]/",
            "http://[fd00::1]/",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(url), "{url}");
        }
        assert!(allowed("https://www.ikea.com/fr/fr/"));
        assert!(allowed("https://1.1.1.1/"));
    }

    #[tokio::test]
    async fn a_name_that_points_to_this_machine_is_refused() {
        assert!(PublicResolver.resolve("localhost".parse().unwrap()).await.is_err());
        for url in ["http://localhost:1/a.png", "http://127.0.0.1:1/a.png", "file:///etc/passwd"] {
            assert!(download(url, 10).await.is_err(), "{url}");
        }
    }
}
