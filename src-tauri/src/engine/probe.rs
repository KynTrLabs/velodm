use crate::engine::fs_utils::{categorize_filename, sanitize_filename};
use crate::models::{DownloadHeaders, ProbeResult};
use percent_encoding::percent_decode_str;
use reqwest::header::{
    HeaderMap, HeaderName, HeaderValue, ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH,
    CONTENT_RANGE, CONTENT_TYPE, COOKIE, ETAG, RANGE, REFERER, USER_AGENT,
};
use reqwest::Client;
use std::time::Duration;
use url::Url;

pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn build_http_client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .cookie_store(true)
        .connect_timeout(Duration::from_secs(20))
        .pool_max_idle_per_host(16)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
}

pub fn build_header_map(headers: &DownloadHeaders) -> HeaderMap {
    let mut map = HeaderMap::new();
    let ua = headers
        .user_agent
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_USER_AGENT);
    if let Ok(v) = HeaderValue::from_str(ua) {
        map.insert(USER_AGENT, v);
    }
    if let Some(ref cookie) = headers.cookie {
        if !cookie.trim().is_empty() {
            if let Ok(v) = HeaderValue::from_str(cookie) {
                map.insert(COOKIE, v);
            }
        }
    }
    if let Some(ref referer) = headers.referer {
        if !referer.trim().is_empty() {
            if let Ok(v) = HeaderValue::from_str(referer) {
                map.insert(REFERER, v);
            }
        }
    }
    for (k, v) in &headers.custom {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            map.insert(name, val);
        }
    }
    map
}

/// Probe a URL using HEAD first, falling back to GET Range: bytes=0-0 if needed.
pub async fn probe_url(
    client: &Client,
    url: &str,
    headers: &DownloadHeaders,
) -> Result<ProbeResult, String> {
    let base_headers = build_header_map(headers);

    // 1. Try HEAD first
    let head_res = client.head(url).headers(base_headers.clone()).send().await;

    let mut final_url = url.to_string();
    let mut total_bytes: u64 = 0;
    let mut accept_ranges = false;
    let mut etag: Option<String> = None;
    let mut mime_type: Option<String> = None;
    let mut disposition_filename: Option<String> = None;
    let mut need_range_fallback = true;

    if let Ok(resp) = head_res {
        if resp.status().is_success() {
            final_url = resp.url().to_string();
            let h = resp.headers();

            if let Some(cl) = h
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
            {
                total_bytes = cl;
            }

            if let Some(ar) = h.get(ACCEPT_RANGES).and_then(|v| v.to_str().ok()) {
                accept_ranges = ar.to_ascii_lowercase().contains("bytes");
            }

            etag = h.get(ETAG).and_then(|v| v.to_str().ok()).map(|s| s.to_string());
            mime_type = h
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.split(';').next().unwrap_or(s).trim().to_string());

            if let Some(cd) = h.get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) {
                disposition_filename = parse_content_disposition(cd);
            }

            // If we got both length > 0 and clear Accept-Ranges, no need for fallback
            if total_bytes > 0 && accept_ranges {
                need_range_fallback = false;
            }
        }
    }

    // 2. Fallback: GET with Range: bytes=0-0
    if need_range_fallback {
        let mut range_headers = base_headers;
        range_headers.insert(RANGE, HeaderValue::from_static("bytes=0-0"));

        let get_resp = client
            .get(url)
            .headers(range_headers)
            .send()
            .await
            .map_err(|e| format!("Network error probing URL: {}", e))?;

        let status = get_resp.status();
        if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err(format!("Server returned HTTP {}", status));
        }

        final_url = get_resp.url().to_string();
        let h = get_resp.headers();

        if status == reqwest::StatusCode::PARTIAL_CONTENT {
            accept_ranges = true;
            if let Some(cr) = h.get(CONTENT_RANGE).and_then(|v| v.to_str().ok()) {
                if let Some(total) = parse_content_range_total(cr) {
                    total_bytes = total;
                }
            }
        } else {
            if let Some(cl) = h
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
            {
                if total_bytes == 0 {
                    total_bytes = cl;
                }
            }
            if let Some(ar) = h.get(ACCEPT_RANGES).and_then(|v| v.to_str().ok()) {
                if ar.to_ascii_lowercase().contains("bytes") {
                    accept_ranges = true;
                }
            }
        }

        if etag.is_none() {
            etag = h.get(ETAG).and_then(|v| v.to_str().ok()).map(|s| s.to_string());
        }
        if mime_type.is_none() {
            mime_type = h
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
        }
        if disposition_filename.is_none() {
            if let Some(cd) = h.get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) {
                disposition_filename = parse_content_disposition(cd);
            }
        }
    }

    let raw_name = disposition_filename
        .or_else(|| filename_from_url(&final_url))
        .unwrap_or_else(|| default_filename_from_mime(mime_type.as_deref()));

    let filename = sanitize_filename(&raw_name);
    let suggested_category = categorize_filename(&filename);

    Ok(ProbeResult {
        url: url.to_string(),
        final_url,
        filename,
        total_bytes,
        accept_ranges,
        etag,
        mime_type,
        suggested_category,
    })
}

fn parse_content_range_total(header: &str) -> Option<u64> {
    // Format: "bytes 0-0/123456" or "bytes 0-0/*"
    let slash_idx = header.rfind('/')?;
    let total_str = header[slash_idx + 1..].trim();
    if total_str == "*" {
        return None;
    }
    total_str.parse::<u64>().ok()
}

pub fn parse_content_disposition(header: &str) -> Option<String> {
    // Check RFC 5987 filename*=UTF-8''... first
    for part in header.split(';') {
        let p = part.trim();
        if let Some(rest) = p.strip_prefix("filename*=") {
            let val = rest.trim().trim_matches('"');
            if let Some(idx) = val.find("''") {
                let encoded = &val[idx + 2..];
                if let Ok(decoded) = percent_decode_str(encoded).decode_utf8() {
                    let s = decoded.trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
    }
    // Check standard filename="..."
    for part in header.split(';') {
        let p = part.trim();
        let lower = p.to_ascii_lowercase();
        if lower.starts_with("filename=") {
            let val = p[9..].trim().trim_matches('"').trim_matches('\'');
            if !val.is_empty() {
                if let Ok(decoded) = percent_decode_str(val).decode_utf8() {
                    return Some(decoded.to_string());
                }
                return Some(val.to_string());
            }
        }
    }
    None
}

fn filename_from_url(url_str: &str) -> Option<String> {
    let parsed = Url::parse(url_str).ok()?;
    let seg = parsed.path_segments()?.rfind(|s| !s.is_empty())?;
    let decoded = percent_decode_str(seg).decode_utf8_lossy().to_string();
    let trimmed = decoded.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn default_filename_from_mime(mime: Option<&str>) -> String {
    let ext = match mime.unwrap_or("") {
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "audio/mpeg" => "mp3",
        "application/zip" => "zip",
        "application/pdf" => "pdf",
        "application/x-msdownload" => "exe",
        "text/plain" => "txt",
        _ => "bin",
    };
    format!("download.{}", ext)
}
