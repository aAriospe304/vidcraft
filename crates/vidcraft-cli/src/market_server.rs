//! A self-hostable VidCraft style market.
//!
//! The `vidcraft-market` client talks to three endpoints under `{base}`:
//!
//! * `GET  {base}/styles` → array of listings
//! * `GET  {base}/styles/{id}` → a `.style` JSON document
//! * `POST {base}/styles` → store a `.style` JSON document, answer `{style_id}`
//!
//! This module is that server: a directory of `.style` files plus a tiny
//! tokio HTTP/1.1 handler, so `vidcraft market serve` makes the marketplace
//! usable end-to-end with no external service.

use serde::Deserialize;
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Serve a style directory on `bind:port`.
pub async fn serve(
    bind: &str,
    port: u16,
    dir: PathBuf,
    token: Option<String>,
) -> anyhow::Result<()> {
    std::fs::create_dir_all(&dir)?;
    let listener = TcpListener::bind((bind, port)).await?;
    println!(
        "VidCraft Style Market: http://{}:{}/api/v1/styles  (root: {})",
        bind,
        port,
        dir.display()
    );
    println!(
        "  upload auth: {}",
        if token.is_some() {
            "bearer token required"
        } else {
            "open (local use only)"
        }
    );
    loop {
        let (stream, _peer) = listener.accept().await?;
        let dir = dir.clone();
        let token = token.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(stream, dir, token.as_deref()).await {
                eprintln!("market request failed: {e}");
            }
        });
    }
}

async fn handle(mut stream: TcpStream, dir: PathBuf, token: Option<&str>) -> anyhow::Result<()> {
    let (head, body) = read_request(&mut stream).await?;
    let first = head.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("/");
    let (path, query) = match raw_path.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_path, ""),
    };
    let path = path.trim_end_matches('/');

    let (status, payload, ctype) = match (method, path) {
        ("GET", "/api/v1/health") | ("GET", "/api/health") => (
            200,
            serde_json::json!({
                "ok": true,
                "name": "vidcraft-market",
                "version": env!("CARGO_PKG_VERSION"),
                "styles": count_styles(&dir),
            })
            .to_string(),
            "application/json; charset=utf-8",
        ),
        ("GET", "/api/v1/styles") => {
            let listing = list_styles(&dir, query);
            (
                200,
                serde_json::to_string(&listing).unwrap_or_else(|_| "[]".into()),
                "application/json; charset=utf-8",
            )
        }
        ("GET", p) if p.starts_with("/api/v1/styles/") => {
            let id = p.trim_start_matches("/api/v1/styles/");
            match load_style(&dir, id) {
                Some(text) => {
                    record_download(&dir, id);
                    (200, text, "application/json; charset=utf-8")
                }
                None => (
                    404,
                    serde_json::json!({ "ok": false, "error": "style not found" }).to_string(),
                    "application/json; charset=utf-8",
                ),
            }
        }
        ("POST", "/api/v1/styles") if token.is_some() && !authorized(&head, token.unwrap()) => (
            401,
            serde_json::json!({ "ok": false, "error": "invalid or missing bearer token" })
                .to_string(),
            "application/json; charset=utf-8",
        ),
        ("POST", "/api/v1/styles") => match publish(&dir, &body) {
            Ok(id) => (
                200,
                serde_json::json!({ "style_id": id }).to_string(),
                "application/json; charset=utf-8",
            ),
            Err(e) => (
                400,
                serde_json::json!({ "ok": false, "error": e }).to_string(),
                "application/json; charset=utf-8",
            ),
        },
        ("GET", "/") => (200, landing_page(&dir), "text/html; charset=utf-8"),
        _ => (
            404,
            serde_json::json!({ "ok": false, "error": "not found" }).to_string(),
            "application/json; charset=utf-8",
        ),
    };

    write_response(&mut stream, status, ctype, &payload, path == "/").await?;
    Ok(())
}

#[derive(serde::Serialize)]
struct Listing {
    style_id: String,
    name: String,
    blogger_type: String,
    author: String,
    downloads: u64,
    rating: f64,
    tags: Vec<String>,
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=')
            && k == key
        {
            return Some(url_decode(v));
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let s = s.replace('+', " ");
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn count_styles(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("style"))
                .count()
        })
        .unwrap_or(0)
}

fn list_styles(dir: &Path, query: &str) -> Vec<Listing> {
    let q = query_param(query, "q").unwrap_or_default().to_lowercase();
    let want_type = query_param(query, "blogger_type")
        .unwrap_or_default()
        .to_lowercase();
    let limit: usize = query_param(query, "limit")
        .and_then(|l| l.parse().ok())
        .unwrap_or(50);

    let stats = load_stats(dir);
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("style") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let style_id = v["style_id"]
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                });
            let name = v["style_name"].as_str().unwrap_or(&style_id).to_string();
            let blogger_type = v["blogger_type"]["primary"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let author = v["meta"]["author"]
                .as_str()
                .unwrap_or("community")
                .to_string();
            let tags: Vec<String> = v["mood"]["tags"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|t| t.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();

            if !q.is_empty() {
                let hay =
                    format!("{name} {blogger_type} {author} {}", tags.join(" ")).to_lowercase();
                if !hay.contains(&q) {
                    continue;
                }
            }
            if !want_type.is_empty() && blogger_type.to_lowercase() != want_type {
                continue;
            }

            let downloads = stats.get(&style_id).copied().unwrap_or(0);
            out.push(Listing {
                style_id,
                name,
                blogger_type,
                author,
                downloads,
                rating: 5.0,
                tags,
            });
            if out.len() >= limit {
                break;
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// `Authorization: Bearer <token>` on the request head.
fn authorized(head: &str, token: &str) -> bool {
    head.lines().any(|l| {
        let lower = l.to_ascii_lowercase();
        lower.starts_with("authorization:")
            && l.split(':').nth(1).map(|v| v.trim()) == Some(format!("Bearer {token}").as_str())
    })
}

/// Download counters live in `<dir>/stats.json` next to the styles.
fn stats_path(dir: &Path) -> PathBuf {
    dir.join("stats.json")
}

fn load_stats(dir: &Path) -> std::collections::BTreeMap<String, u64> {
    std::fs::read_to_string(stats_path(dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn record_download(dir: &Path, id: &str) {
    let mut stats = load_stats(dir);
    *stats.entry(id.to_string()).or_insert(0) += 1;
    if let Ok(json) = serde_json::to_string_pretty(&stats) {
        let _ = std::fs::write(stats_path(dir), json);
    }
}

fn safe_id(id: &str) -> Option<String> {
    if id.is_empty() || id.len() > 128 {
        return None;
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    Some(id.to_string())
}

fn load_style(dir: &Path, id: &str) -> Option<String> {
    let id = safe_id(id)?;
    let path = dir.join(format!("{id}.style"));
    std::fs::read_to_string(path).ok()
}

fn publish(dir: &Path, body: &str) -> Result<String, String> {
    let profile =
        vidcraft_core::StyleProfile::from_json(body).map_err(|e| format!("invalid .style: {e}"))?;
    let id = profile.style_id.to_string();
    let id = safe_id(&id).ok_or_else(|| "style_id is not a safe file name".to_string())?;
    let path = dir.join(format!("{id}.style"));
    std::fs::write(&path, body).map_err(|e| format!("write failed: {e}"))?;
    Ok(id)
}

fn landing_page(dir: &Path) -> String {
    let listings = list_styles(dir, "");
    let rows: String = listings
        .iter()
        .map(|l| {
            format!(
                "<li><code>{}</code> · {} · <span class=\"t\">{}</span> · {} download(s)</li>",
                html_escape(&l.style_id),
                html_escape(&l.name),
                html_escape(&l.blogger_type),
                l.downloads
            )
        })
        .collect();
    format!(
        r#"<!doctype html><html lang="zh"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>VidCraft Style Market</title>
<style>
 body{{background:#0d1117;color:#e6edf3;font:15px/1.6 system-ui,"Segoe UI",sans-serif;margin:0;padding:48px 24px}}
 h1{{font-size:26px;margin:0 0 6px}} .sub{{color:#8b949e;margin:0 0 28px}}
 ul{{list-style:none;padding:0;display:grid;gap:8px;max-width:900px}}
 li{{background:#161b22;border:1px solid #21262d;border-radius:8px;padding:10px 14px}}
 code{{color:#22d3ee}} .t{{color:#8b949e}}
 footer{{margin-top:32px;color:#6e7681;font-size:13px}}
</style>
<h1>VidCraft Style Market</h1>
<p class="sub">{} 个 .style · API: <code>GET /api/v1/styles</code>, <code>GET /api/v1/styles/{{id}}</code>, <code>POST /api/v1/styles</code></p>
<ul>{}</ul>
<footer>Apache-2.0 · vidcraft</footer></html>"#,
        listings.len(),
        if rows.is_empty() {
            "<li>还没有上传任何 .style —— 用 <code>vidcraft market upload x.style</code></li>"
                .to_string()
        } else {
            rows
        }
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

async fn read_request(stream: &mut TcpStream) -> std::io::Result<(String, String)> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    let mut header_end: Option<usize> = None;

    loop {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&buf[..n]);
        if let Some(pos) = find_subsequence(&raw, b"\r\n\r\n") {
            header_end = Some(pos + 4);
            break;
        }
        if raw.len() > 256 * 1024 {
            break;
        }
    }

    let header_end = header_end.unwrap_or(raw.len());
    let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
    let content_len = head
        .lines()
        .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
        .and_then(|l| l.split(':').nth(1))
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(0);

    let mut body = raw[header_end.min(raw.len())..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&buf[..n]);
    }
    Ok((head, String::from_utf8_lossy(&body).to_string()))
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

async fn write_response(
    stream: &mut TcpStream,
    status: u16,
    ctype: &str,
    body: &str,
    cors: bool,
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "Unknown",
    };
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        status,
        reason,
        ctype,
        body.len()
    );
    if cors {
        head.push_str("Access-Control-Allow-Origin: *\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.flush().await?;
    Ok(())
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct UploadProbe {
    style_id: Option<String>,
}
