use super::{DEFAULT_SYNC_KEY, SyncClient, SyncSecrets, join_url_paths, now_unix_secs, truncate_body};
use anyhow::{Context, Result, bail};
use hmac::{Hmac, Mac};
use reqwest::StatusCode;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy)]
pub struct S3RequestParams<'a> {
    pub method: &'a str,
    pub endpoint: &'a str,
    pub region: &'a str,
    pub bucket: &'a str,
    pub key: &'a str,
    pub path_style: bool,
    pub access_key: &'a str,
    pub secret_key: &'a str,
    pub payload: &'a [u8],
    pub unix_secs: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedS3Request {
    pub url: String,
    pub host: String,
    pub canonical_uri: String,
    pub amz_date: String,
    pub payload_hash: String,
    pub authorization: String,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct S3Target<'a> {
    pub(super) endpoint: &'a str,
    pub(super) region: &'a str,
    pub(super) bucket: &'a str,
    pub(super) key: &'a str,
    pub(super) path_style: bool,
}

pub fn sign_s3_request(params: &S3RequestParams<'_>) -> Result<SignedS3Request> {
    let method = params.method.trim().to_ascii_uppercase();
    if method.is_empty() {
        bail!("Méthode HTTP S3 vide");
    }

    let bucket = params.bucket.trim().trim_matches('/');
    if bucket.is_empty() {
        bail!("Nom du bucket S3 requis");
    }

    let key_raw = params.key.trim().trim_start_matches('/');
    let key = if key_raw.is_empty() {
        DEFAULT_SYNC_KEY
    } else {
        key_raw
    };

    let access_key = params.access_key.trim();
    let secret_key = params.secret_key.trim();
    if access_key.is_empty() || secret_key.is_empty() {
        bail!("Clés d'accès S3 requises");
    }

    let region = {
        let r = params.region.trim();
        if r.is_empty() { "us-east-1" } else { r }
    };

    let (scheme, authority, base_path) = parse_s3_endpoint(params.endpoint)?;
    let (host, raw_path) = if params.path_style {
        let path = join_url_paths(&[base_path, bucket, key]);
        (normalize_host(&scheme, authority), path)
    } else {
        let host_with_bucket = format!("{bucket}.{}", normalize_host(&scheme, authority));
        let path = join_url_paths(&[base_path, key]);
        (host_with_bucket, path)
    };

    let canonical_uri = uri_encode_path(&raw_path);
    let url = format!("{scheme}://{host}{canonical_uri}");

    let (date_stamp, amz_date) = format_utc_timestamps(params.unix_secs);
    let payload_hash = sha256_hex(params.payload);

    let canonical_headers = format!(
        "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
    );
    let signed_headers = "host;x-amz-content-sha256;x-amz-date";
    let canonical_request = format!(
        "{method}\n{canonical_uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let canonical_request_hash = sha256_hex(canonical_request.as_bytes());

    let credential_scope = format!("{date_stamp}/{region}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{credential_scope}\n{canonical_request_hash}"
    );

    let k_secret = format!("AWS4{secret_key}");
    let k_date = hmac_sha256(k_secret.as_bytes(), date_stamp.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, b"s3");
    let k_signing = hmac_sha256(&k_service, b"aws4_request");
    let signature = hex::encode(hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={access_key}/{credential_scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );

    Ok(SignedS3Request {
        url,
        host,
        canonical_uri,
        amz_date,
        payload_hash,
        authorization,
    })
}

/// Formats a Unix timestamp (seconds since 1970-01-01T00:00:00Z) as `(YYYYMMDD, YYYYMMDDTHHMMSSZ)`.
pub fn format_utc_timestamps(unix_secs: i64) -> (String, String) {
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil-from-days algorithm (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    let date_stamp = format!("{year:04}{month:02}{day:02}");
    let amz_date = format!("{date_stamp}T{hour:02}{minute:02}{second:02}Z");
    (date_stamp, amz_date)
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC-SHA256 accepts any key length");
    mac.update(data);
    let result = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

fn parse_s3_endpoint(endpoint: &str) -> Result<(String, &str, &str)> {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        bail!("Endpoint S3 requis");
    }

    let (scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        ("https".to_string(), r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        ("http".to_string(), r)
    } else {
        ("https".to_string(), trimmed)
    };

    let (authority, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].trim_matches('/')),
        None => (rest, ""),
    };

    if authority.is_empty() {
        bail!("Endpoint S3 invalide : hôte manquant");
    }

    Ok((scheme, authority, base_path))
}

fn normalize_host(scheme: &str, authority: &str) -> String {
    let lower = authority.to_ascii_lowercase();
    if scheme == "https" {
        lower.strip_suffix(":443").unwrap_or(&lower).to_string()
    } else if scheme == "http" {
        lower.strip_suffix(":80").unwrap_or(&lower).to_string()
    } else {
        lower
    }
}

fn uri_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len() + 8);
    if !path.starts_with('/') {
        out.push('/');
    }
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char);
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0f) as usize] as char);
            }
        }
    }
    out
}

fn require_s3_credentials(secrets: &SyncSecrets) -> Result<(&str, &str)> {
    let access_key = secrets
        .s3_access_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Clé d'accès S3 (Access Key ID) manquante")?;
    let secret_key = secrets
        .s3_secret_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("Clé secrète S3 (Secret Access Key) manquante")?;
    Ok((access_key, secret_key))
}

impl SyncClient {
    pub(super) async fn pull_s3(
        &self,
        target: S3Target<'_>,
        secrets: &SyncSecrets,
    ) -> Result<Option<Vec<u8>>> {
        let (access_key, secret_key) = require_s3_credentials(secrets)?;
        let signed = sign_s3_request(&S3RequestParams {
            method: "GET",
            endpoint: target.endpoint,
            region: target.region,
            bucket: target.bucket,
            key: target.key,
            path_style: target.path_style,
            access_key,
            secret_key,
            payload: &[],
            unix_secs: now_unix_secs(),
        })?;

        let response = self
            .client
            .get(&signed.url)
            .header(reqwest::header::HOST, &signed.host)
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .send()
            .await
            .context("requête S3 GET impossible")?;

        let status = response.status();
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!("Erreur S3 ({status}) : {}", truncate_body(&body));
        }

        let bytes = response
            .bytes()
            .await
            .context("lecture de la réponse S3 impossible")?;
        Ok(Some(bytes.to_vec()))
    }

    pub(super) async fn push_s3(
        &self,
        target: S3Target<'_>,
        secrets: &SyncSecrets,
        data: &[u8],
    ) -> Result<()> {
        let (access_key, secret_key) = require_s3_credentials(secrets)?;
        let signed = sign_s3_request(&S3RequestParams {
            method: "PUT",
            endpoint: target.endpoint,
            region: target.region,
            bucket: target.bucket,
            key: target.key,
            path_style: target.path_style,
            access_key,
            secret_key,
            payload: data,
            unix_secs: now_unix_secs(),
        })?;

        let response = self
            .client
            .put(&signed.url)
            .header(reqwest::header::HOST, &signed.host)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .body(data.to_vec())
            .send()
            .await
            .context("requête S3 PUT impossible")?;

        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            bail!("Échec de l'envoi S3 ({status}) : {}", truncate_body(&body));
        }
        Ok(())
    }

    pub(super) async fn test_s3(&self, target: S3Target<'_>, secrets: &SyncSecrets) -> Result<String> {
        let (access_key, secret_key) = require_s3_credentials(secrets)?;
        let signed = sign_s3_request(&S3RequestParams {
            method: "HEAD",
            endpoint: target.endpoint,
            region: target.region,
            bucket: target.bucket,
            key: target.key,
            path_style: target.path_style,
            access_key,
            secret_key,
            payload: &[],
            unix_secs: now_unix_secs(),
        })?;

        let response = self
            .client
            .head(&signed.url)
            .header(reqwest::header::HOST, &signed.host)
            .header("x-amz-content-sha256", &signed.payload_hash)
            .header("x-amz-date", &signed.amz_date)
            .header(reqwest::header::AUTHORIZATION, &signed.authorization)
            .send()
            .await
            .context("connexion au serveur S3 impossible")?;

        let status = response.status();
        if status.is_success() || status == StatusCode::NOT_FOUND {
            return Ok(format!("Connexion S3 réussie (bucket {})", target.bucket));
        }
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            bail!("Authentification S3 refusée ({status})");
        }
        let body = response.text().await.unwrap_or_default();
        bail!("Erreur S3 ({status}) : {}", truncate_body(&body));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_timestamps_known_dates() {
        assert_eq!(
            format_utc_timestamps(0),
            ("19700101".to_string(), "19700101T000000Z".to_string())
        );
        // 2013-05-24T00:00:00Z (AWS SigV4 reference date)
        assert_eq!(
            format_utc_timestamps(1_369_353_600),
            ("20130524".to_string(), "20130524T000000Z".to_string())
        );
        // 2026-12-20T00:00:00Z
        assert_eq!(
            format_utc_timestamps(1_797_724_800),
            ("20261220".to_string(), "20261220T000000Z".to_string())
        );
        // 2026-12-20T21:44:14Z
        assert_eq!(
            format_utc_timestamps(1_797_803_054),
            ("20261220".to_string(), "20261220T214414Z".to_string())
        );
        // Leap day: 2024-02-29T12:30:45Z
        assert_eq!(
            format_utc_timestamps(1_709_209_845),
            ("20240229".to_string(), "20240229T123045Z".to_string())
        );
        // Century leap day: 2000-02-29T23:59:59Z
        assert_eq!(
            format_utc_timestamps(951_868_799),
            ("20000229".to_string(), "20000229T235959Z".to_string())
        );
    }

    #[test]
    fn sigv4_signature_is_deterministic_and_matches_known_vector() {
        let params = S3RequestParams {
            method: "GET",
            endpoint: "https://s3.amazonaws.com",
            region: "us-east-1",
            bucket: "examplebucket",
            key: "test.txt",
            path_style: false,
            access_key: "AKIAIOSFODNN7EXAMPLE",
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            payload: b"",
            unix_secs: 1_369_353_600, // 2013-05-24T00:00:00Z
        };

        let first = sign_s3_request(&params).unwrap();
        let second = sign_s3_request(&params).unwrap();
        assert_eq!(first, second);

        assert_eq!(first.url, "https://examplebucket.s3.amazonaws.com/test.txt");
        assert_eq!(first.host, "examplebucket.s3.amazonaws.com");
        assert_eq!(first.canonical_uri, "/test.txt");
        assert_eq!(first.amz_date, "20130524T000000Z");
        assert_eq!(
            first.payload_hash,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        // Verified independently against AWS SigV4 (SHA256 + HMAC-SHA256 chain)
        // for GET /test.txt on examplebucket.s3.amazonaws.com without Range header.
        assert_eq!(
            first.authorization,
            "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature=df548e2ce037944d03f3e68682813b093763996d597cf890ca3d9037fd231eb4"
        );
    }

    #[test]
    fn sigv4_path_style_and_uri_encoding() {
        let signed = sign_s3_request(&S3RequestParams {
            method: "PUT",
            endpoint: "http://localhost:9000/",
            region: "auto",
            bucket: "brain-notes",
            key: "folder/my sync.json",
            path_style: true,
            access_key: "minioadmin",
            secret_key: "minioadmin",
            payload: br#"{"version":1}"#,
            unix_secs: 1_797_724_800,
        })
        .unwrap();

        assert_eq!(
            signed.url,
            "http://localhost:9000/brain-notes/folder/my%20sync.json"
        );
        assert_eq!(signed.host, "localhost:9000");
        assert_eq!(signed.canonical_uri, "/brain-notes/folder/my%20sync.json");
        assert_eq!(signed.amz_date, "20261220T000000Z");
        assert!(signed.authorization.starts_with(
            "AWS4-HMAC-SHA256 Credential=minioadmin/20261220/auto/s3/aws4_request, SignedHeaders=host;x-amz-content-sha256;x-amz-date, Signature="
        ));
    }
}
