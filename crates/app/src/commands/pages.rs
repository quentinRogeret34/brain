use crate::state::{CmdResult, err};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::{Client, Url, header, redirect};
use serde::Serialize;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REDIRECTS: usize = 5;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const HEAD_END: &[u8] = b"</head>";

static CLIENT: LazyLock<reqwest::Result<Client>> = LazyLock::new(|| {
    Client::builder()
        .user_agent(concat!("Mozilla/5.0 (compatible; Brain/", env!("CARGO_PKG_VERSION"), "; link preview)"))
        .timeout(TIMEOUT)
        .dns_resolver(Arc::new(PublicResolver))
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > MAX_REDIRECTS || !is_public_page(attempt.url()) {
                attempt.error("redirection refusée")
            } else {
                attempt.follow()
            }
        }))
        .build()
});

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
fn is_public_page(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    matches!(url.scheme(), "http" | "https") && host.parse().map_or(true, is_public)
}

fn decode(bytes: Vec<u8>) -> String {
    match std::str::from_utf8(&bytes) {
        Err(error) if error.error_len().is_some() => bytes.into_iter().map(char::from).collect(),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    }
}

#[derive(Serialize)]
pub(crate) struct PageHead {
    url: String,
    html: String,
}

/// The start of a web page, up to the end of its head. The interface reads its title and image.
#[tauri::command]
pub(crate) async fn fetch_page_head(url: String) -> CmdResult<PageHead> {
    let url = Url::parse(&url).map_err(err)?;
    if !is_public_page(&url) {
        return Err("Cette adresse n'a pas d'aperçu".into());
    }
    let client = CLIENT.as_ref().map_err(err)?;
    let mut response = client
        .get(url)
        .header(header::ACCEPT, "text/html,application/xhtml+xml")
        .header(header::ACCEPT_LANGUAGE, "fr,en;q=0.8")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(err)?;
    let is_html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|kind| kind.contains("html"));
    if !is_html {
        return Err("Cette adresse n'est pas une page web".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(err)? {
        let unread = bytes.len().saturating_sub(HEAD_END.len());
        bytes.extend_from_slice(&chunk);
        let ended = bytes[unread..].windows(HEAD_END.len()).any(|part| part.eq_ignore_ascii_case(HEAD_END));
        if ended || bytes.len() >= MAX_BYTES {
            break;
        }
    }
    Ok(PageHead {
        url: response.url().to_string(),
        html: decode(bytes),
    })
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

    #[test]
    fn a_name_that_points_to_this_machine_is_refused() {
        let result = tauri::async_runtime::block_on(fetch_page_head("http://localhost:1/".into()));
        assert!(result.is_err());
        let resolved = tauri::async_runtime::block_on(PublicResolver.resolve("localhost".parse().unwrap()));
        assert!(resolved.is_err());
    }

    #[test]
    fn old_encodings_and_cut_characters_are_read() {
        assert_eq!(decode(b"caf\xe9 noir".to_vec()), "café noir");
        assert_eq!(decode("été".as_bytes()[..4].to_vec()), "ét\u{fffd}");
    }
}
