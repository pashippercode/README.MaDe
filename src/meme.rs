use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use regex::Regex;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use url::Url;

pub const DEFAULT_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
pub const DEFAULT_REFERER: &str = "https://cubk.cn/";
pub const DEFAULT_TIMEOUT_MS: u64 = 4500;
pub const DEFAULT_MIN_BYTES: u64 = 2048;
pub const DEFAULT_MAX_PROBE_BYTES: usize = 1024 * 1024 * 2;
pub const DEFAULT_VERIFY_CONCURRENCY: usize = 8;

const BLOCKED_HOSTS: [&str; 17] = [
    "699pic.com",
    "588ku.com",
    "nipic.com",
    "vcg.com",
    "veer.com",
    "shutterstock.com",
    "istockphoto.com",
    "gettyimages.com",
    "dreamstime.com",
    "123rf.com",
    "alamy.com",
    "ibaotu.com",
    "51yuansu.com",
    "90sheji.com",
    "58pic.com",
    "ooopic.com",
    "pic.sogou.com",
];

const WATERMARK_HOSTS: [&str; 1] = ["qiubiaoqing.com"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ImageFormat {
    pub format: &'static str,
    pub ext: &'static str,
}

pub const FORMAT_PNG: ImageFormat = ImageFormat {
    format: "png",
    ext: ".png",
};
pub const FORMAT_JPEG: ImageFormat = ImageFormat {
    format: "jpeg",
    ext: ".jpg",
};
pub const FORMAT_GIF: ImageFormat = ImageFormat {
    format: "gif",
    ext: ".gif",
};
pub const FORMAT_WEBP: ImageFormat = ImageFormat {
    format: "webp",
    ext: ".webp",
};

pub fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() < 4 {
        return None;
    }
    if bytes[0] == 0x89 && bytes[1] == 0x50 && bytes[2] == 0x4e && bytes[3] == 0x47 {
        return Some(FORMAT_PNG);
    }
    if bytes[0] == 0xff && bytes[1] == 0xd8 && bytes[2] == 0xff {
        return Some(FORMAT_JPEG);
    }
    if bytes[0] == 0x47 && bytes[1] == 0x49 && bytes[2] == 0x46 && bytes[3] == 0x38 {
        return Some(FORMAT_GIF);
    }
    if bytes.len() >= 12
        && bytes[0] == 0x52
        && bytes[1] == 0x49
        && bytes[2] == 0x46
        && bytes[3] == 0x46
        && bytes[8] == 0x57
        && bytes[9] == 0x45
        && bytes[10] == 0x42
        && bytes[11] == 0x50
    {
        return Some(FORMAT_WEBP);
    }
    None
}

fn decode_named_entity(name: &str) -> Option<char> {
    match name.to_ascii_lowercase().as_str() {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => None,
    }
}

pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let Some(end) = tail[1..].find(';').map(|i| i + 1) else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..end];
        let decoded = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            decode_named_entity(entity)
        };
        match decoded {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=end]),
        }
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

fn clean_title(raw: &str) -> String {
    let without_tags = Regex::new(r"<[^>]*>")
        .expect("正则合法")
        .replace_all(raw, "");
    let decoded = decode_html_entities(&without_tags);
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn normalize_http_url(raw: &str) -> String {
    let trimmed = decode_html_entities(raw.trim()).replace("\\/", "/");
    let lower = trimmed.to_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return String::new();
    }
    match Url::parse(&trimmed) {
        Ok(url) => url.to_string(),
        Err(_) => String::new(),
    }
}

fn host_of(url: &str) -> Option<String> {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
}

fn host_matches(host: &str, domain: &str) -> bool {
    let host = host.to_lowercase();
    let domain = domain.to_lowercase();
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn is_blocked_url(url: &str) -> bool {
    let Some(host) = host_of(url) else {
        return true;
    };
    BLOCKED_HOSTS
        .iter()
        .any(|domain| host_matches(&host, domain))
}

fn strip_watermark_query(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_string();
    };
    let host = parsed.host_str().unwrap_or("").to_string();
    let has_watermark = WATERMARK_HOSTS
        .iter()
        .any(|domain| host_matches(&host, domain))
        || parsed
            .query()
            .is_some_and(|q| q.to_lowercase().contains("watermark"));
    if has_watermark {
        parsed.set_query(None);
    }
    parsed.to_string()
}

fn sanitize_filename(input: &str, max_len: usize) -> String {
    let mut cleaned = String::with_capacity(input.len());
    for c in input.chars() {
        if c.is_control()
            || c.is_whitespace()
            || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        {
            cleaned.push('_');
        } else {
            cleaned.push(c);
        }
    }
    while cleaned.contains("__") {
        cleaned = cleaned.replace("__", "_");
    }
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == '_').to_string();
    let base = if trimmed.is_empty() {
        "meme".to_string()
    } else {
        trimmed
    };
    if base.chars().count() > max_len {
        base.chars()
            .take(max_len)
            .collect::<String>()
            .trim_end_matches('_')
            .to_string()
    } else {
        base
    }
}

fn elapsed_ms(start: Instant) -> u64 {
    start.elapsed().as_millis() as u64
}

fn request(url: &str) -> ureq::Request {
    ureq::get(url).set("User-Agent", DEFAULT_UA)
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VerifyResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub final_url: Option<String>,
    pub status: u16,
    #[serde(rename = "contentType")]
    pub content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_exact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub elapsed_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

pub fn verify_image_url(url: &str, referer: &str, timeout_ms: u64, min_bytes: u64) -> VerifyResult {
    let start = Instant::now();
    let normalized = normalize_http_url(url);
    if normalized.is_empty() {
        return VerifyResult {
            ok: false,
            url: Some(url.to_string()),
            final_url: None,
            status: 0,
            content_type: String::new(),
            format: None,
            ext: None,
            bytes: 0,
            bytes_exact: None,
            referer: Some(referer.to_string()),
            reason: Some("invalid_url".to_string()),
            elapsed_ms: elapsed_ms(start),
            path: None,
        };
    }

    let mut req = request(&normalized)
        .set(
            "Accept",
            "image/avif,image/webp,image/apng,image/*,*/*;q=0.8",
        )
        .timeout(Duration::from_millis(timeout_ms));
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }

    let resp = match req.call() {
        Ok(resp) => resp,
        Err(ureq::Error::Status(code, _)) => {
            return failure(
                &normalized,
                Some(referer),
                0,
                "",
                0,
                &format!("http_{code}"),
                start,
            );
        }
        Err(err) => {
            let reason = if err.to_string().to_lowercase().contains("timed out")
                || err.to_string().to_lowercase().contains("timeout")
            {
                "timeout".to_string()
            } else {
                err.to_string()
            };
            return failure(&normalized, Some(referer), 0, "", 0, &reason, start);
        }
    };

    let status = resp.status();
    let final_url = resp.get_url().to_string();
    let content_type = resp.header("content-type").unwrap_or("").to_lowercase();
    let content_length = resp
        .header("content-length")
        .and_then(|v| v.parse::<u64>().ok());
    let has_content_length = content_length.is_some();
    let is_image_header = content_type.starts_with("image/");

    if status != 200 {
        return VerifyResult {
            ok: false,
            url: Some(normalized),
            final_url: Some(final_url),
            status,
            content_type,
            format: None,
            ext: None,
            bytes: 0,
            bytes_exact: None,
            referer: Some(referer.to_string()),
            reason: Some(format!("http_{status}")),
            elapsed_ms: elapsed_ms(start),
            path: None,
        };
    }

    if let Some(len) = content_length {
        if len < min_bytes {
            return VerifyResult {
                ok: false,
                url: Some(normalized),
                final_url: Some(final_url),
                status,
                content_type,
                format: None,
                ext: None,
                bytes: len,
                bytes_exact: None,
                referer: Some(referer.to_string()),
                reason: Some(format!("too_small_{len}")),
                elapsed_ms: elapsed_ms(start),
                path: None,
            };
        }
    }

    let mut reader = resp.into_reader();
    let mut buffer: Vec<u8> = Vec::new();
    let mut detected: Option<ImageFormat> = None;
    let mut early: Option<VerifyResult> = None;

    loop {
        let mut chunk = [0u8; 8192];
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buffer.extend_from_slice(&chunk[..n]);
                if detected.is_none() && buffer.len() >= 12 {
                    detected = detect_image_format(&buffer);
                    if detected.is_none() && !is_image_header {
                        early = Some(VerifyResult {
                            ok: false,
                            url: Some(normalized.clone()),
                            final_url: Some(final_url.clone()),
                            status,
                            content_type: content_type.clone(),
                            format: None,
                            ext: None,
                            bytes: buffer.len() as u64,
                            bytes_exact: None,
                            referer: Some(referer.to_string()),
                            reason: Some("not_image".to_string()),
                            elapsed_ms: elapsed_ms(start),
                            path: None,
                        });
                        break;
                    }
                }
                let confirmed_size = content_length.unwrap_or(buffer.len() as u64);
                if (detected.is_some() || is_image_header)
                    && confirmed_size >= min_bytes
                    && buffer.len() >= 16
                {
                    early = Some(ok_result(
                        &normalized,
                        &final_url,
                        status,
                        &content_type,
                        detected,
                        confirmed_size,
                        has_content_length,
                        referer,
                        start,
                    ));
                    break;
                }
                if buffer.len() >= DEFAULT_MAX_PROBE_BYTES {
                    break;
                }
            }
            Err(err) => {
                early = Some(failure(
                    &normalized,
                    Some(referer),
                    status,
                    &content_type,
                    buffer.len() as u64,
                    &err.to_string(),
                    start,
                ));
                break;
            }
        }
    }

    if let Some(result) = early {
        return result;
    }

    if buffer.len() < 12 {
        return VerifyResult {
            ok: false,
            url: Some(normalized),
            final_url: Some(final_url),
            status,
            content_type,
            format: None,
            ext: None,
            bytes: buffer.len() as u64,
            bytes_exact: None,
            referer: Some(referer.to_string()),
            reason: Some(format!("too_small_{}", buffer.len())),
            elapsed_ms: elapsed_ms(start),
            path: None,
        };
    }

    if detected.is_none() {
        detected = detect_image_format(&buffer[..buffer.len().min(16)]);
    }
    let final_bytes = content_length.unwrap_or(buffer.len() as u64);
    if detected.is_none() && !is_image_header {
        return VerifyResult {
            ok: false,
            url: Some(normalized),
            final_url: Some(final_url),
            status,
            content_type,
            format: None,
            ext: None,
            bytes: final_bytes,
            bytes_exact: None,
            referer: Some(referer.to_string()),
            reason: Some("not_image".to_string()),
            elapsed_ms: elapsed_ms(start),
            path: None,
        };
    }
    if final_bytes < min_bytes {
        return VerifyResult {
            ok: false,
            url: Some(normalized),
            final_url: Some(final_url),
            status,
            content_type,
            format: detected.map(|f| f.format.to_string()),
            ext: None,
            bytes: final_bytes,
            bytes_exact: None,
            referer: Some(referer.to_string()),
            reason: Some(format!("too_small_{final_bytes}")),
            elapsed_ms: elapsed_ms(start),
            path: None,
        };
    }

    ok_result(
        &normalized,
        &final_url,
        status,
        &content_type,
        detected,
        final_bytes,
        has_content_length,
        referer,
        start,
    )
}

fn format_or_subtype(content_type: &str, detected: Option<ImageFormat>) -> String {
    detected.map_or_else(
        || {
            content_type
                .strip_prefix("image/")
                .and_then(|rest| rest.split(';').next())
                .filter(|s| !s.is_empty())
                .unwrap_or("unknown")
                .to_string()
        },
        |f| f.format.to_string(),
    )
}

#[allow(clippy::too_many_arguments)]
fn ok_result(
    url: &str,
    final_url: &str,
    status: u16,
    content_type: &str,
    detected: Option<ImageFormat>,
    bytes: u64,
    bytes_exact: bool,
    referer: &str,
    start: Instant,
) -> VerifyResult {
    VerifyResult {
        ok: true,
        url: Some(url.to_string()),
        final_url: Some(final_url.to_string()),
        status,
        content_type: content_type.to_string(),
        format: Some(format_or_subtype(content_type, detected)),
        ext: Some(detected.map_or(".bin", |f| f.ext).to_string()),
        bytes,
        bytes_exact: Some(bytes_exact),
        referer: Some(referer.to_string()),
        reason: None,
        elapsed_ms: elapsed_ms(start),
        path: None,
    }
}

fn failure(
    url: &str,
    referer: Option<&str>,
    status: u16,
    content_type: &str,
    bytes: u64,
    reason: &str,
    start: Instant,
) -> VerifyResult {
    VerifyResult {
        ok: false,
        url: Some(url.to_string()),
        final_url: None,
        status,
        content_type: content_type.to_string(),
        format: None,
        ext: None,
        bytes,
        bytes_exact: None,
        referer: referer.map(str::to_string),
        reason: Some(reason.to_string()),
        elapsed_ms: elapsed_ms(start),
        path: None,
    }
}

pub fn verify_local_file(file_path: &str, min_bytes: u64) -> VerifyResult {
    let start = Instant::now();
    let abs_path = std::fs::canonicalize(file_path).unwrap_or_else(|_| {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(file_path)
    });
    let path_str = abs_path.to_string_lossy().to_string();

    let meta = match std::fs::metadata(&abs_path) {
        Ok(meta) => meta,
        Err(err) => {
            return local_failure(&path_str, 0, None, &err.to_string(), start);
        }
    };
    if !meta.is_file() {
        return local_failure(&path_str, 0, None, "not_a_file", start);
    }
    let bytes = match std::fs::read(&abs_path) {
        Ok(bytes) => bytes,
        Err(err) => {
            return local_failure(&path_str, 0, None, &err.to_string(), start);
        }
    };
    let detected = detect_image_format(&bytes);
    let Some(detected) = detected else {
        return local_failure(&path_str, bytes.len() as u64, None, "invalid_magic", start);
    };
    if (bytes.len() as u64) < min_bytes {
        return local_failure(
            &path_str,
            bytes.len() as u64,
            Some(detected),
            &format!("too_small_{}", bytes.len()),
            start,
        );
    }
    VerifyResult {
        ok: true,
        url: None,
        final_url: None,
        status: 0,
        content_type: String::new(),
        format: Some(detected.format.to_string()),
        ext: Some(detected.ext.to_string()),
        bytes: bytes.len() as u64,
        bytes_exact: None,
        referer: None,
        reason: None,
        elapsed_ms: elapsed_ms(start),
        path: Some(path_str),
    }
}

fn local_failure(
    path: &str,
    bytes: u64,
    format: Option<ImageFormat>,
    reason: &str,
    start: Instant,
) -> VerifyResult {
    VerifyResult {
        ok: false,
        url: None,
        final_url: None,
        status: 0,
        content_type: String::new(),
        format: format.map(|f| f.format.to_string()),
        ext: None,
        bytes,
        bytes_exact: None,
        referer: None,
        reason: Some(reason.to_string()),
        elapsed_ms: elapsed_ms(start),
        path: Some(path.to_string()),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub ok: bool,
    pub local_path: String,
    pub file_name: String,
    pub url: String,
    pub used_fallback: bool,
    pub strategy: String,
    pub format: String,
    pub ext: String,
    pub bytes: u64,
}

struct FetchResult {
    bytes: Vec<u8>,
    detected: ImageFormat,
}

fn fetch_image_buffer(
    url: &str,
    referer: &str,
    timeout_ms: u64,
    min_bytes: u64,
) -> Result<FetchResult, String> {
    let mut req = request(url)
        .set(
            "Accept",
            "image/avif,image/webp,image/apng,image/*,*/*;q=0.8",
        )
        .timeout(Duration::from_millis(timeout_ms));
    if !referer.is_empty() {
        req = req.set("Referer", referer);
    }
    let resp = req.call().map_err(|err| match err {
        ureq::Error::Status(code, _) => format!("HTTP {code}"),
        other => other.to_string(),
    })?;
    let mut bytes = Vec::new();
    let mut reader = resp.into_reader().take(64 * 1024 * 1024);
    reader
        .read_to_end(&mut bytes)
        .map_err(|err| err.to_string())?;
    if (bytes.len() as u64) < min_bytes {
        return Err(format!(
            "Image too small ({} bytes < {min_bytes})",
            bytes.len()
        ));
    }
    let Some(detected) = detect_image_format(&bytes) else {
        return Err("Invalid image magic bytes".to_string());
    };
    Ok(FetchResult { bytes, detected })
}

pub fn download_meme_image(
    url: &str,
    dest_dir: &str,
    filename_hint: &str,
    fallback_url: Option<&str>,
    referer: &str,
    timeout_ms: u64,
    min_bytes: u64,
) -> Result<DownloadResult, String> {
    let normalized = normalize_http_url(url);
    let stripped = if normalized.is_empty() {
        String::new()
    } else {
        strip_watermark_query(&normalized)
    };
    let fallback = fallback_url.map(normalize_http_url).unwrap_or_default();

    struct Attempt {
        url: String,
        referer: String,
        label: &'static str,
    }
    let mut attempts: Vec<Attempt> = Vec::new();
    if !stripped.is_empty() {
        attempts.push(Attempt {
            url: stripped.clone(),
            referer: String::new(),
            label: if stripped != normalized {
                "raw_watermark_stripped"
            } else {
                "raw_direct"
            },
        });
    }
    if !normalized.is_empty() && normalized != stripped {
        attempts.push(Attempt {
            url: normalized.clone(),
            referer: String::new(),
            label: "raw_original",
        });
    }
    if !fallback.is_empty() && !attempts.iter().any(|a| a.url == fallback) {
        attempts.push(Attempt {
            url: fallback.clone(),
            referer: referer.to_string(),
            label: "fallback_embed",
        });
    }
    if attempts.is_empty() {
        return Err(format!("No valid image URL to download: {url}"));
    }

    let mut errors: Vec<String> = Vec::new();
    let mut chosen: Option<(FetchResult, usize)> = None;
    for (index, attempt) in attempts.iter().enumerate() {
        match fetch_image_buffer(&attempt.url, &attempt.referer, timeout_ms, min_bytes) {
            Ok(result) => {
                chosen = Some((result, index));
                break;
            }
            Err(err) => errors.push(format!("{}({}): {err}", attempt.label, attempt.url)),
        }
    }
    let (chosen, index) =
        chosen.ok_or_else(|| format!("All download attempts failed: {}", errors.join(" | ")))?;

    std::fs::create_dir_all(dest_dir).map_err(|err| err.to_string())?;
    let hash = {
        let digest = Sha1::digest(attempts[index].url.as_bytes());
        hex_prefix(&digest, 8)
    };
    let safe_name = sanitize_filename(filename_hint, 36);
    let file_name = format!("{safe_name}_{hash}{}", chosen.detected.ext);
    let local_path = Path::new(dest_dir).join(&file_name);
    std::fs::write(&local_path, &chosen.bytes).map_err(|err| err.to_string())?;

    Ok(DownloadResult {
        ok: true,
        local_path: local_path.to_string_lossy().to_string(),
        file_name,
        url: attempts[index].url.clone(),
        used_fallback: attempts[index].label == "fallback_embed",
        strategy: attempts[index].label.to_string(),
        format: chosen.detected.format.to_string(),
        ext: chosen.detected.ext.to_string(),
        bytes: chosen.bytes.len() as u64,
    })
}

fn hex_prefix(bytes: &[u8], len: usize) -> String {
    let mut out = String::new();
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
        if out.len() >= len {
            break;
        }
    }
    out[..len].to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStat {
    pub ok: bool,
    pub count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchItem {
    pub source: String,
    pub title: String,
    pub embed_url: String,
    pub raw_url: String,
    pub verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes_exact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_strategy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used_fallback: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOutput {
    pub query: String,
    pub verified: bool,
    pub referer: String,
    pub total_candidates: usize,
    pub source_stats: BTreeMap<String, SourceStat>,
    pub results: Vec<SearchItem>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
struct Candidate {
    source: &'static str,
    title: String,
    embed_candidates: Vec<String>,
    raw_url: String,
}

fn json_str<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(|v| v.as_str())
}

fn push_embed(list: &mut Vec<String>, url: String) {
    if !url.is_empty() && !is_blocked_url(&url) && !list.contains(&url) {
        list.push(url);
    }
}

fn search_baidu(query: &str, timeout_ms: u64) -> Result<Vec<Candidate>, String> {
    let encoded = utf8_percent_encode(query, NON_ALPHANUMERIC).to_string();
    let url = format!(
        "https://image.baidu.com/search/acjson?tn=resultjson_com&ipn=rj&ct=201326592&ie=utf-8&oe=utf-8&word={encoded}&pn=0&rn=20"
    );
    let resp = request(&url)
        .set("Referer", "https://image.baidu.com/")
        .set("Accept", "application/json, text/plain, */*")
        .set("Accept-Language", "zh-CN,zh;q=0.9")
        .timeout(Duration::from_millis(timeout_ms))
        .call()
        .map_err(|err| format!("Baidu {err}"))?;
    let text = resp
        .into_string()
        .map_err(|err| format!("Baidu body {err}"))?;

    let rows: Vec<serde_json::Value> = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) => value
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default(),
        Err(_) => parse_baidu_fallback(&text),
    };

    let mut out = Vec::new();
    for row in rows {
        if !row.is_object() {
            continue;
        }
        let middle = normalize_http_url(json_str(&row, "middleURL").unwrap_or(""));
        let thumb = normalize_http_url(json_str(&row, "thumbURL").unwrap_or(""));
        let mut embeds = Vec::new();
        push_embed(&mut embeds, middle.clone());
        push_embed(&mut embeds, thumb);
        let Some(primary) = embeds.first().cloned() else {
            continue;
        };
        let title_raw = json_str(&row, "fromPageTitleEnc")
            .or_else(|| json_str(&row, "fromPageTitle"))
            .unwrap_or(query);
        out.push(Candidate {
            source: "baidu",
            title: clean_title(title_raw),
            embed_candidates: embeds,
            raw_url: primary,
        });
    }
    Ok(out)
}

fn parse_baidu_fallback(text: &str) -> Vec<serde_json::Value> {
    let block_re =
        Regex::new(r#"\x7b[^{}]*"middleURL"\s*:\s*"[^"]+"[^{}]*\x7d"#).expect("正则合法");
    let field_re =
        |key: &str| Regex::new(&format!(r#""{key}"\s*:\s*"([^"]*)""#)).expect("正则合法");
    let mid_re = field_re("middleURL");
    let thumb_re = field_re("thumbURL");
    let title_re = field_re("fromPageTitleEnc");

    let mut rows = Vec::new();
    for block in block_re.find_iter(text) {
        let block = block.as_str();
        let value = |re: &Regex| {
            re.captures(block)
                .and_then(|caps| caps.get(1))
                .map(|m| m.as_str().to_string())
        };
        rows.push(serde_json::json!({
            "middleURL": value(&mid_re).or_else(|| value(&thumb_re)),
            "thumbURL": value(&thumb_re).unwrap_or_default(),
            "fromPageTitleEnc": value(&title_re).unwrap_or_default(),
        }));
    }
    if !rows.is_empty() {
        return rows;
    }
    for caps in mid_re.captures_iter(text) {
        rows.push(serde_json::json!({
            "middleURL": caps.get(1).map(|m| m.as_str()).unwrap_or(""),
            "thumbURL": "",
            "fromPageTitleEnc": "",
        }));
    }
    rows
}

fn search_bing(query: &str, timeout_ms: u64) -> Result<Vec<Candidate>, String> {
    let encoded = utf8_percent_encode(query, NON_ALPHANUMERIC).to_string();
    let url = format!("https://cn.bing.com/images/async?q={encoded}&first=0&count=20&mmasync=1");
    let resp = request(&url)
        .set("Referer", "https://cn.bing.com/images")
        .set("Accept-Language", "zh-CN,zh;q=0.9")
        .timeout(Duration::from_millis(timeout_ms))
        .call()
        .map_err(|err| format!("Bing {err}"))?;
    let html = resp
        .into_string()
        .map_err(|err| format!("Bing body {err}"))?;

    let meta_re = Regex::new(r#"m="([^"]*?)""#).expect("正则合法");
    let mut out = Vec::new();
    for caps in meta_re.captures_iter(&html) {
        let decoded = decode_html_entities(caps.get(1).map_or("", |m| m.as_str()));
        let Ok(meta) = serde_json::from_str::<serde_json::Value>(&decoded) else {
            continue;
        };
        let murl = normalize_http_url(json_str(&meta, "murl").unwrap_or(""));
        let turl = normalize_http_url(json_str(&meta, "turl").unwrap_or(""));
        if murl.is_empty() && turl.is_empty() {
            continue;
        }
        if !murl.is_empty() && is_blocked_url(&murl) {
            continue;
        }
        let mut embeds = Vec::new();
        push_embed(&mut embeds, murl.clone());
        push_embed(&mut embeds, turl.clone());
        if embeds.is_empty() {
            continue;
        }
        let clean_raw = if murl.is_empty() {
            turl
        } else {
            strip_watermark_query(&murl)
        };
        out.push(Candidate {
            source: "bing",
            title: clean_title(
                json_str(&meta, "t")
                    .or_else(|| json_str(&meta, "desc"))
                    .unwrap_or(query),
            ),
            embed_candidates: embeds,
            raw_url: clean_raw,
        });
    }
    Ok(out)
}

fn search_so360(query: &str, timeout_ms: u64) -> Result<Vec<Candidate>, String> {
    let encoded = utf8_percent_encode(query, NON_ALPHANUMERIC).to_string();
    let url = format!("https://image.so.com/j?q={encoded}&src=srp&sn=0&pn=15");
    let resp = request(&url)
        .set("Referer", "https://image.so.com/")
        .set("Accept", "application/json, text/plain, */*")
        .set("Accept-Language", "zh-CN,zh;q=0.9")
        .timeout(Duration::from_millis(timeout_ms))
        .call()
        .map_err(|err| format!("360 {err}"))?;
    let value = resp
        .into_json::<serde_json::Value>()
        .map_err(|err| format!("360 body {err}"))?;
    let rows = value
        .get("list")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for row in rows {
        if !row.is_object() {
            continue;
        }
        let img = normalize_http_url(json_str(&row, "img").unwrap_or(""));
        let thumb = normalize_http_url(json_str(&row, "thumb").unwrap_or(""));
        if !img.is_empty() && is_blocked_url(&img) {
            continue;
        }
        let mut embeds = Vec::new();
        push_embed(&mut embeds, img.clone());
        push_embed(&mut embeds, thumb.clone());
        if embeds.is_empty() {
            continue;
        }
        out.push(Candidate {
            source: "so360",
            title: clean_title(json_str(&row, "title").unwrap_or(query)),
            embed_candidates: embeds,
            raw_url: if img.is_empty() {
                thumb
            } else {
                strip_watermark_query(&img)
            },
        });
    }
    Ok(out)
}

fn interleave(mut lists: Vec<Vec<Candidate>>) -> Vec<Candidate> {
    let max_len = lists.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = Vec::new();
    for i in 0..max_len {
        for list in &mut lists {
            if i < list.len() {
                out.push(list[i].clone());
            }
        }
    }
    out
}

pub fn search_meme_images(
    query: &str,
    limit: usize,
    verify: bool,
    download_dir: Option<&str>,
    referer: &str,
    timeout_ms: u64,
    min_bytes: u64,
) -> Result<SearchOutput, String> {
    let trimmed_query = query.trim();
    if trimmed_query.is_empty() {
        return Err("search_meme_images requires a non-empty query string".to_string());
    }
    let start = Instant::now();
    let limit = limit.max(1);

    let (baidu, bing, so360) = std::thread::scope(|scope| {
        let baidu = scope.spawn(|| search_baidu(trimmed_query, timeout_ms));
        let bing = scope.spawn(|| search_bing(trimmed_query, timeout_ms));
        let so360 = scope.spawn(|| search_so360(trimmed_query, timeout_ms));
        (
            baidu
                .join()
                .unwrap_or_else(|_| Err("baidu worker panicked".to_string())),
            bing.join()
                .unwrap_or_else(|_| Err("bing worker panicked".to_string())),
            so360
                .join()
                .unwrap_or_else(|_| Err("360 worker panicked".to_string())),
        )
    });

    let mut stats = BTreeMap::new();
    let mut lists: Vec<Vec<Candidate>> = Vec::new();
    for (name, result) in [("baidu", baidu), ("bing", bing), ("so360", so360)] {
        match result {
            Ok(items) => {
                stats.insert(
                    name.to_string(),
                    SourceStat {
                        ok: true,
                        count: items.len(),
                        error: None,
                    },
                );
                lists.push(items);
            }
            Err(err) => {
                stats.insert(
                    name.to_string(),
                    SourceStat {
                        ok: false,
                        count: 0,
                        error: Some(err),
                    },
                );
                lists.push(Vec::new());
            }
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut deduped = Vec::new();
    for item in interleave(lists) {
        let key = if item.raw_url.is_empty() {
            item.embed_candidates.first().cloned().unwrap_or_default()
        } else {
            item.raw_url.clone()
        };
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        deduped.push(item);
    }
    let total_candidates = deduped.len();

    let mut results: Vec<SearchItem> = Vec::new();
    let mut used = std::collections::HashSet::new();

    if !verify {
        for item in &deduped {
            if results.len() >= limit {
                break;
            }
            let Some(embed_url) = item.embed_candidates.first().cloned() else {
                continue;
            };
            if !used.insert(embed_url.clone()) {
                continue;
            }
            results.push(SearchItem {
                source: item.source.to_string(),
                title: item.title.clone(),
                embed_url,
                raw_url: item.raw_url.clone(),
                verified: false,
                status: None,
                format: None,
                bytes: None,
                bytes_exact: None,
                local_path: None,
                download_strategy: None,
                used_fallback: None,
                download_error: None,
            });
        }
    } else {
        let probe_count = deduped.len().min((limit * 4).max(24));
        let verified_items = std::thread::scope(|scope| {
            let handles: Vec<_> = deduped[..probe_count]
                .iter()
                .map(|item| {
                    scope.spawn(move || {
                        for candidate_url in &item.embed_candidates {
                            let check =
                                verify_image_url(candidate_url, referer, timeout_ms, min_bytes);
                            if check.ok {
                                return Some(SearchItem {
                                    source: item.source.to_string(),
                                    title: item.title.clone(),
                                    embed_url: candidate_url.clone(),
                                    raw_url: if item.raw_url.is_empty() {
                                        candidate_url.clone()
                                    } else {
                                        item.raw_url.clone()
                                    },
                                    verified: true,
                                    status: Some(check.status),
                                    format: check.format.clone(),
                                    bytes: Some(check.bytes),
                                    bytes_exact: check.bytes_exact,
                                    local_path: None,
                                    download_strategy: None,
                                    used_fallback: None,
                                    download_error: None,
                                });
                            }
                        }
                        None
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok().flatten())
                .collect::<Vec<_>>()
        });

        let mut passed: Vec<(SearchItem, bool)> = verified_items
            .into_iter()
            .map(|item| {
                let is_https = item.embed_url.starts_with("https://");
                (item, is_https)
            })
            .collect();
        passed.sort_by_key(|a| std::cmp::Reverse(a.1));

        for (item, _) in passed {
            if results.len() >= limit {
                break;
            }
            if !used.insert(item.embed_url.clone()) {
                continue;
            }
            results.push(item);
        }
    }

    if let Some(dir) = download_dir {
        for (idx, item) in results.iter_mut().enumerate() {
            let prefix = format!("{:02}", idx + 1);
            let hint = format!(
                "{prefix}_{}",
                sanitize_filename(
                    if item.title.is_empty() {
                        trimmed_query
                    } else {
                        &item.title
                    },
                    24
                )
            );
            match download_meme_image(
                if item.raw_url.is_empty() {
                    &item.embed_url
                } else {
                    &item.raw_url
                },
                dir,
                &hint,
                Some(&item.embed_url),
                referer,
                timeout_ms.max(6000),
                min_bytes,
            ) {
                Ok(dl) => {
                    item.local_path = Some(dl.local_path);
                    item.bytes = Some(dl.bytes);
                    item.format = Some(dl.format);
                    item.download_strategy = Some(dl.strategy);
                    item.used_fallback = Some(dl.used_fallback);
                }
                Err(err) => {
                    item.local_path = None;
                    item.download_error = Some(err);
                }
            }
        }
    }

    Ok(SearchOutput {
        query: trimmed_query.to_string(),
        verified: verify,
        referer: referer.to_string(),
        total_candidates,
        source_stats: stats,
        results,
        elapsed_ms: elapsed_ms(start),
    })
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "unknown".to_string();
    }
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
