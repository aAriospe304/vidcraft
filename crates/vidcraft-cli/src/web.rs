//! VidCraft local Web UI server (`vidcraft serve`).
//!
//! Minimal HTTP/1.1 server on tokio: serves the single-page UI and a small
//! JSON API (styles list / extract / generate). Binds to 127.0.0.1 only.

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use vidcraft_core::VidCraftConfig;

const WEB_UI: &str = include_str!("web_ui.html");

/// Start the HTTP server on 127.0.0.1:port.
pub async fn serve(port: u16, config: VidCraftConfig) -> anyhow::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("VidCraft Web UI listening on http://127.0.0.1:{}", port);
    println!("VidCraft Web UI: http://127.0.0.1:{}", port);
    loop {
        let (stream, _) = listener.accept().await?;
        let cfg = config.clone();
        tokio::spawn(async move {
            if let Err(e) = handle(stream, cfg).await {
                tracing::debug!("http handler: {}", e);
            }
        });
    }
}

/// Read a full HTTP request (headers + body per Content-Length).
async fn read_request(stream: &mut TcpStream) -> std::io::Result<(String, String)> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];

    // read until end of headers
    loop {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&buf[..n]);
        if let Some(pos) = find_headers_end(&raw) {
            let head = String::from_utf8_lossy(&raw[..pos]).to_string();
            let mut body = raw[pos + 4..].to_vec();
            // content-length
            let content_len: usize = head
                .lines()
                .find_map(|l| {
                    let lower = l.to_lowercase();
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        v.trim().parse().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            while body.len() < content_len {
                let n = stream.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&buf[..n]);
            }
            let body_str = String::from_utf8_lossy(&body).to_string();
            return Ok((head, body_str));
        }
    }
    Ok((String::from_utf8_lossy(&raw).to_string(), String::new()))
}

fn find_headers_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|w| w == b"\r\n\r\n")
}

async fn write_response(
    stream: &mut TcpStream,
    status: u16,
    ctype: &str,
    body: &str,
) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n",
        status,
        status_text(status),
        ctype,
        body.len()
    );
    stream.write_all(resp.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.flush().await?;
    Ok(())
}

fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn json_ok<T: Serialize>(value: &T) -> (u16, String) {
    (
        200,
        serde_json::to_string(value).unwrap_or_else(|_| "{\"ok\":true}".into()),
    )
}

fn json_err(status: u16, msg: &str) -> (u16, String) {
    (
        status,
        serde_json::to_string(&serde_json::json!({ "ok": false, "error": msg })).unwrap(),
    )
}

async fn handle(mut stream: TcpStream, config: VidCraftConfig) -> anyhow::Result<()> {
    let (head, body) = read_request(&mut stream).await?;
    let first = head.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");
    let path = path.split('?').next().unwrap_or(path);

    let (status, resp) = match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => (200u16, "__HTML__".to_string()),
        ("GET", "/api/health") => {
            let (s, j) = json_ok(&serde_json::json!({
                "ok": true, "version": env!("CARGO_PKG_VERSION"), "name": "vidcraft"
            }));
            (s, j)
        }
        ("GET", "/api/styles") => list_styles().await,
        ("POST", "/api/extract") => handle_extract(&config, &body).await,
        ("POST", "/api/generate") => handle_generate(&config, &body).await,
        _ => json_err(404, "not found"),
    };

    let ctype = if path == "/" || path == "/index.html" {
        "text/html; charset=utf-8"
    } else {
        "application/json; charset=utf-8"
    };

    // For HTML, replace the placeholder with the real page
    let body_out = if resp == "__HTML__" {
        WEB_UI.to_string()
    } else {
        resp
    };
    write_response(&mut stream, status, ctype, &body_out).await?;
    Ok(())
}

async fn list_styles() -> (u16, String) {
    #[derive(Serialize)]
    struct StyleInfo {
        file: String,
        name: String,
        blogger_type: String,
    }

    let mut styles = Vec::new();
    if let Ok(rd) = std::fs::read_dir("styles") {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("style") {
                continue;
            }
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let mut name = file.clone();
            let mut bt = String::new();
            if let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
            {
                name = v["style_name"].as_str().unwrap_or(&file).to_string();
                bt = v["blogger_type"]["primary"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
            }
            styles.push(StyleInfo {
                file,
                name,
                blogger_type: bt,
            });
        }
    }
    styles.sort_by(|a, b| a.file.cmp(&b.file));
    let (s, j) = json_ok(&serde_json::json!({ "ok": true, "styles": styles }));
    (s, j)
}

#[derive(Deserialize)]
struct ExtractReq {
    video: String,
    #[serde(default = "default_out_style")]
    output: String,
    #[serde(default = "default_depth")]
    depth: String,
}

fn default_out_style() -> String {
    "output.style".into()
}
fn default_depth() -> String {
    "full".into()
}

async fn handle_extract(config: &VidCraftConfig, body: &str) -> (u16, String) {
    let req: ExtractReq = match serde_json::from_str(body) {
        Ok(r) => r,
        Err(e) => return json_err(400, &format!("bad request: {}", e)),
    };
    if req.video.trim().is_empty() {
        return json_err(400, "video path is empty");
    }
    let depth = match req.depth.as_str() {
        "visual_only" => vidcraft_style::ExtractionDepth::VisualOnly,
        "template_only" => vidcraft_style::ExtractionDepth::TemplateOnly,
        _ => vidcraft_style::ExtractionDepth::Full,
    };
    let gateway = vidcraft_ai_gateway::AiGateway::new(config.ai.clone());
    match vidcraft_style::StyleAnalyzer::new()
        .extract(
            vidcraft_style::StyleExtractionConfig {
                video_path: req.video.clone(),
                user_hint: None,
                extraction_depth: depth,
                keyframe_count: 30,
            },
            Some(&gateway),
        )
        .await
    {
        Ok(profile) => {
            let json = match profile.to_json() {
                Ok(j) => j,
                Err(e) => return json_err(500, &format!("serialize: {}", e)),
            };
            if let Err(e) = std::fs::write(&req.output, &json) {
                return json_err(500, &format!("write {}: {}", req.output, e));
            }
            let (s, j) = json_ok(&serde_json::json!({
                "ok": true,
                "output": req.output,
                "blogger_type": profile.blogger_type.primary,
                "confidence": profile.meta.overall_confidence,
                "messages": profile.messages,
            }));
            (s, j)
        }
        Err(e) => json_err(500, &format!("extraction failed: {}", e)),
    }
}

#[derive(Deserialize)]
struct GenerateReq {
    text: String,
    style: String,
    #[serde(default = "default_out_video")]
    output: String,
    #[serde(default)]
    platform: Option<String>,
    #[serde(default)]
    materials: Vec<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    bgm: Option<String>,
    #[serde(default)]
    voiceover: Option<String>,
    #[serde(default)]
    beat_sync: bool,
    #[serde(default)]
    beats_per_cut: Option<u32>,
    #[serde(default)]
    snap: Option<f64>,
    #[serde(default)]
    transcript: Vec<String>,
    #[serde(default)]
    captions_file: Option<String>,
    #[serde(default)]
    gpu: bool,
    #[serde(default)]
    lut: Option<String>,
    #[serde(default)]
    transition: Option<String>,
}

fn default_out_video() -> String {
    "output.mp4".into()
}

async fn handle_generate(config: &VidCraftConfig, body: &str) -> (u16, String) {
    let req: GenerateReq = match serde_json::from_str(body) {
        Ok(r) => r,
        Err(e) => return json_err(400, &format!("bad request: {}", e)),
    };
    if req.text.trim().is_empty() {
        return json_err(400, "text is empty");
    }
    if req.style.trim().is_empty() {
        return json_err(400, "style path is empty");
    }

    let orchestrator = vidcraft_pipeline::PipelineOrchestrator::new(config.clone());
    let input = vidcraft_core::PipelineInput {
        creative_text: req.text,
        reference_video: None,
        style_file: Some(req.style),
        user_materials: req.materials,
        bgm_path: req.bgm,
        blogger_type: None,
        target_duration_sec: req.duration,
        output_path: req.output,
        platform: req.platform,
        voiceover_path: req.voiceover,
        beat_sync: req.beat_sync,
        beats_per_cut: req.beats_per_cut,
        snap_tolerance_sec: req.snap,
        transcript: req.transcript,
        captions_file: req.captions_file,
        gpu: req.gpu,
        lut: req.lut,
        transition: req.transition,
    };

    match orchestrator.run(input).await {
        Ok(out) => {
            let (s, j) = json_ok(&serde_json::json!({
                "ok": true,
                "video_path": out.video_path,
                "similarity": out.similarity_score,
                "review_rounds": out.review_rounds,
                "messages": out.messages,
                "edit_plan": out.edit_plan,
            }));
            (s, j)
        }
        Err(e) => json_err(500, &format!("generation failed: {}", e)),
    }
}
