use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::time::Duration;

const MAX_WEB_RESULTS: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct WebSearchHit {
    title: String,
    url: String,
    snippet: String,
}

/// Lightweight keyless web search via DuckDuckGo HTML with Instant Answer API fallback.
pub async fn web_search(client: &reqwest::Client, query: &str) -> Result<Value> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(json!({ "query": "", "results": [] }));
    }

    let encoded = percent_encode(trimmed);
    let mut hits = fetch_ddg_html(client, &encoded).await.unwrap_or_default();

    let mut fallback_error: Option<String> = None;
    if hits.is_empty() {
        match fetch_ddg_instant_answer(client, &encoded).await {
            Ok(found) => hits = found,
            Err(err) => fallback_error = Some(err.to_string()),
        }
    }

    hits.truncate(MAX_WEB_RESULTS);

    if hits.is_empty()
        && let Some(err) = fallback_error
    {
        return Ok(json!({
            "query": trimmed,
            "results": [],
            "warning": format!("Recherche web indisponible : {err}")
        }));
    }

    Ok(json!({
        "query": trimmed,
        "results": hits
    }))
}

async fn fetch_ddg_html(client: &reqwest::Client, encoded_query: &str) -> Result<Vec<WebSearchHit>> {
    let url = format!("https://html.duckduckgo.com/html/?q={encoded_query}");
    let response = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(
            reqwest::header::USER_AGENT,
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
        )
        .header(reqwest::header::ACCEPT_LANGUAGE, "fr-FR,fr;q=0.9,en;q=0.8")
        .send()
        .await
        .context("requête DuckDuckGo HTML impossible")?;

    if !response.status().is_success() {
        bail!("DuckDuckGo HTML {}", response.status());
    }

    let html = response.text().await.context("lecture HTML DuckDuckGo impossible")?;
    Ok(parse_ddg_html(&html, MAX_WEB_RESULTS))
}

async fn fetch_ddg_instant_answer(
    client: &reqwest::Client,
    encoded_query: &str,
) -> Result<Vec<WebSearchHit>> {
    let url = format!(
        "https://api.duckduckgo.com/?q={encoded_query}&format=json&no_html=1&skip_disambig=1"
    );
    let response = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header(reqwest::header::USER_AGENT, "Brain/0.1")
        .send()
        .await
        .context("requête DuckDuckGo Instant Answer impossible")?;

    if !response.status().is_success() {
        bail!("DuckDuckGo API {}", response.status());
    }

    let body: Value = response
        .json()
        .await
        .context("réponse JSON DuckDuckGo invalide")?;

    let mut hits = Vec::new();
    let mut seen_urls = HashSet::new();

    if let (Some(abstract_text), Some(abstract_url)) = (
        body.get("AbstractText").and_then(Value::as_str),
        body.get("AbstractURL").and_then(Value::as_str),
    ) && !abstract_text.trim().is_empty()
        && !abstract_url.trim().is_empty()
    {
        let title = body
            .get("Heading")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(abstract_url)
            .trim()
            .to_string();
        let url_str = abstract_url.trim().to_string();
        if seen_urls.insert(url_str.clone()) {
            hits.push(WebSearchHit {
                title,
                url: url_str,
                snippet: abstract_text.trim().to_string(),
            });
        }
    }

    if let Some(topics) = body.get("RelatedTopics").and_then(Value::as_array) {
        collect_ddg_topics(topics, &mut hits, &mut seen_urls, MAX_WEB_RESULTS);
    }

    Ok(hits)
}

fn collect_ddg_topics(
    topics: &[Value],
    hits: &mut Vec<WebSearchHit>,
    seen_urls: &mut HashSet<String>,
    limit: usize,
) {
    for topic in topics {
        if hits.len() >= limit {
            break;
        }
        if let Some(nested) = topic.get("Topics").and_then(Value::as_array) {
            collect_ddg_topics(nested, hits, seen_urls, limit);
            continue;
        }
        let Some(text) = topic.get("Text").and_then(Value::as_str) else {
            continue;
        };
        let Some(url) = topic.get("FirstURL").and_then(Value::as_str) else {
            continue;
        };
        let clean_text = text.trim();
        let clean_url = url.trim();
        if clean_text.is_empty() || clean_url.is_empty() {
            continue;
        }
        if !seen_urls.insert(clean_url.to_string()) {
            continue;
        }
        let (title, snippet) = match clean_text.split_once(" - ") {
            Some((head, rest)) => (head.trim().to_string(), rest.trim().to_string()),
            None => (clean_text.to_string(), clean_text.to_string()),
        };
        hits.push(WebSearchHit {
            title,
            url: clean_url.to_string(),
            snippet,
        });
    }
}

fn parse_ddg_html(html: &str, limit: usize) -> Vec<WebSearchHit> {
    let mut hits = Vec::new();
    let mut seen_urls = HashSet::new();
    let mut cursor = 0;

    while hits.len() < limit {
        let Some(rel_anchor_class) = html[cursor..].find("result__a") else {
            break;
        };
        let class_pos = cursor + rel_anchor_class;
        let Some(tag_start) = html[..class_pos].rfind("<a") else {
            cursor = class_pos + "result__a".len();
            continue;
        };
        let Some(rel_tag_end) = html[tag_start..].find('>') else {
            break;
        };
        let tag_end = tag_start + rel_tag_end;
        let open_tag = &html[tag_start..=tag_end];

        let Some(rel_close_a) = html[tag_end + 1..].find("</a>") else {
            break;
        };
        let close_a = tag_end + 1 + rel_close_a;
        let raw_title = &html[tag_end + 1..close_a];

        cursor = close_a + "</a>".len();

        let Some(raw_href) = extract_html_attr(open_tag, "href") else {
            continue;
        };
        let decoded_href = decode_html_entities(raw_href);
        let url = unwrap_ddg_url(&decoded_href);
        if !url.starts_with("http://") && !url.starts_with("https://") {
            continue;
        }
        if !seen_urls.insert(url.clone()) {
            continue;
        }

        let title = collapse_whitespace(&decode_html_entities(&strip_html_tags(raw_title)));
        if title.is_empty() {
            continue;
        }

        let next_result_end = html[cursor..]
            .find("result__a")
            .map(|offset| cursor + offset)
            .unwrap_or(html.len());
        let block = &html[cursor..next_result_end];
        let snippet = extract_class_inner_text(block, "result__snippet").unwrap_or_default();

        hits.push(WebSearchHit {
            title,
            url,
            snippet,
        });
    }

    hits
}

fn extract_class_inner_text(fragment: &str, class_needle: &str) -> Option<String> {
    let class_pos = fragment.find(class_needle)?;
    let tag_start = fragment[..class_pos].rfind('<')?;
    let tag_end = tag_start + fragment[tag_start..].find('>')?;
    let tag_name: String = fragment[tag_start + 1..tag_end]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if tag_name.is_empty() {
        return None;
    }
    let close_needle = format!("</{tag_name}>");
    let close_pos = tag_end + 1 + fragment[tag_end + 1..].find(&close_needle)?;
    let raw_inner = &fragment[tag_end + 1..close_pos];
    let text = collapse_whitespace(&decode_html_entities(&strip_html_tags(raw_inner)));
    if text.is_empty() { None } else { Some(text) }
}

fn extract_html_attr<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    for quote in ['"', '\''] {
        let needle = format!("{attr}={quote}");
        if let Some(start) = tag.find(&needle) {
            let value_start = start + needle.len();
            if let Some(end) = tag[value_start..].find(quote) {
                return Some(&tag[value_start..value_start + end]);
            }
        }
    }
    None
}

fn unwrap_ddg_url(href: &str) -> String {
    let trimmed = href.trim();
    if let Some(query_pos) = trimmed.find('?') {
        for pair in trimmed[query_pos + 1..].split('&') {
            if let Some(encoded) = pair.strip_prefix("uddg=") {
                let decoded = percent_decode(encoded);
                if decoded.starts_with("http://") || decoded.starts_with("https://") {
                    return decoded;
                }
            }
        }
    }
    if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn strip_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for ch in input.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&'
            && let Some(rel_semi) = input[i..].find(';')
            && rel_semi <= 10
        {
            let entity = &input[i + 1..i + rel_semi];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" | "#x27" => Some('\''),
                "nbsp" => Some(' '),
                s if s.starts_with("#x") || s.starts_with("#X") => {
                    u32::from_str_radix(&s[2..], 16).ok().and_then(char::from_u32)
                }
                s if s.starts_with('#') => s[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                i += rel_semi + 1;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            other => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[(other >> 4) as usize] as char);
                out.push(HEX[(other & 0x0F) as usize] as char);
            }
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duckduckgo_html_and_unwraps_redirects() {
        let html = r#"
            <div class="result">
                <a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Farticle%3Fa%3D1&amp;rut=abc">Mémoire &amp; Apprentissage</a>
                <a class="result__snippet">Le <b>rappel actif</b> renforce la rétention à long terme.</a>
            </div>
        "#;

        let hits = parse_ddg_html(html, 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Mémoire & Apprentissage");
        assert_eq!(hits[0].url, "https://example.com/article?a=1");
        assert_eq!(
            hits[0].snippet,
            "Le rappel actif renforce la rétention à long terme."
        );
    }
}
