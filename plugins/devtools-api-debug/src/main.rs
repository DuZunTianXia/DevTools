use std::io::{self, BufRead, BufWriter, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use reqwest::Method;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HttpHeader {
    key: String,
    value: String,
    #[serde(default = "default_true")]
    enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HttpDebugRequest {
    method: String,
    url: String,
    #[serde(default)]
    headers: Vec<HttpHeader>,
    body: Option<String>,
    timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpDebugResponse {
    status_code: u16,
    status_text: String,
    duration_ms: u64,
    size_bytes: usize,
    headers: Vec<HttpHeader>,
    body: String,
}

fn send_http_request(req: &HttpDebugRequest, default_ua: &str) -> Result<HttpDebugResponse, String> {
    let url = req.url.trim();
    if url.is_empty() {
        return Err("请求 URL 不能为空".into());
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("URL 必须以 http:// 或 https:// 开头".into());
    }

    let method = Method::from_bytes(req.method.trim().to_uppercase().as_bytes())
        .map_err(|_| format!("不支持的 HTTP 方法: {}", req.method))?;

    let timeout = Duration::from_millis(req.timeout_ms.unwrap_or(15_000).clamp(1_000, 120_000));
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .user_agent(default_ua)
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))?;

    let mut request_builder = client.request(method.clone(), url);
    for h in &req.headers {
        if !h.enabled || h.key.trim().is_empty() {
            continue;
        }
        request_builder = request_builder.header(h.key.trim(), h.value.trim());
    }

    if let Some(body) = &req.body {
        if !body.is_empty() && method != Method::GET && method != Method::HEAD {
            request_builder = request_builder.body(body.clone());
        }
    }

    let started = Instant::now();
    let resp = request_builder
        .send()
        .map_err(|e| format!("HTTP 请求失败: {e}"))?;
    let status = resp.status();
    let status_code = status.as_u16();
    let status_text = format!(
        "{} {}",
        status_code,
        status.canonical_reason().unwrap_or("")
    )
    .trim()
    .to_string();

    let mut resp_headers = Vec::new();
    for (k, v) in resp.headers() {
        resp_headers.push(HttpHeader {
            key: k.to_string(),
            value: v.to_str().unwrap_or("<binary>").to_string(),
            enabled: true,
        });
    }

    let bytes = resp.bytes().map_err(|e| format!("读取响应体失败: {e}"))?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let size_bytes = bytes.len();
    let body = String::from_utf8_lossy(&bytes).into_owned();

    Ok(HttpDebugResponse {
        status_code,
        status_text,
        duration_ms,
        size_bytes,
        headers: resp_headers,
        body,
    })
}

fn tcp_probe(target: &str) -> Result<serde_json::Value, String> {
    let addr_str = if target.trim().is_empty() {
        "127.0.0.1:80"
    } else {
        target.trim()
    };
    let mut addrs = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("无法解析地址 {addr_str}: {e}"))?;
    let sock = addrs
        .next()
        .ok_or_else(|| format!("未解析到有效 Socket 地址: {addr_str}"))?;
    let start = Instant::now();
    TcpStream::connect_timeout(&sock, Duration::from_secs(3))
        .map_err(|e| format!("TCP 连接 {addr_str} 失败: {e}"))?;
    Ok(serde_json::json!({
        "target": addr_str,
        "reachable": true,
        "latencyUs": start.elapsed().as_micros()
    }))
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        if raw.trim().is_empty() {
            continue;
        }
        let req_val: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "error": { "code": -32700, "message": format!("JSON 解析失败: {e}") }
                });
                let _ = writeln!(out, "{err_resp}");
                let _ = out.flush();
                continue;
            }
        };

        let id = req_val.get("id").cloned().unwrap_or(serde_json::json!(1));
        let method = req_val.get("method").and_then(|v| v.as_str()).unwrap_or("");
        let input = req_val
            .pointer("/params/input")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let default_ua = req_val
            .pointer("/params/settings/defaultUserAgent")
            .and_then(|v| v.as_str())
            .unwrap_or("Toolbox-ApiDebug/2.0");

        let resp = match method {
            "http_request" => {
                match serde_json::from_str::<HttpDebugRequest>(input)
                    .map_err(|e| format!("请求参数 JSON 无效: {e}"))
                    .and_then(|r| send_http_request(&r, default_ua))
                {
                    Ok(res) => serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "output": serde_json::to_string(&res).unwrap_or_default() }
                    }),
                    Err(err) => serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": { "code": -32000, "message": err }
                    }),
                }
            }
            "tcp_probe" => match tcp_probe(input) {
                Ok(val) => serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "output": val.to_string() }
                }),
                Err(err) => serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32000, "message": err }
                }),
            },
            other => serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("未知方法: {other}") }
            }),
        };

        let _ = writeln!(out, "{resp}");
        let _ = out.flush();
    }
}
