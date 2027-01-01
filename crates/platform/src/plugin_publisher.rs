use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use devtools_core::{
    PluginPackageResult, PluginRecord, PublishRequest, PublishTargetResult, PublisherConfig,
    PublisherTarget,
};
use reqwest::blocking::Client;
use serde_json::{json, Value};

use crate::app_data_dir;
use crate::plugin_host::{self, current_os_name};
use crate::plugin_market;

fn publisher_config_file() -> PathBuf {
    app_data_dir().join("publisher_config.json")
}

pub fn get_publisher_config() -> PublisherConfig {
    let path = publisher_config_file();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<PublisherConfig>(&s).ok())
        .unwrap_or_default()
}

pub fn save_publisher_config(mut config: PublisherConfig) -> Result<PublisherConfig, String> {
    config.targets = config
        .targets
        .into_iter()
        .filter(|t| !t.owner.trim().is_empty() && !t.repo.trim().is_empty())
        .enumerate()
        .map(|(idx, mut t)| {
            t.provider = match t.provider.trim().to_ascii_lowercase().as_str() {
                "gitee" => "gitee".into(),
                _ => "github".into(),
            };
            t.owner = t.owner.trim().trim_matches('/').to_string();
            t.repo = t.repo.trim().trim_matches('/').to_string();
            t.branch = if t.branch.trim().is_empty() {
                "main".into()
            } else {
                t.branch.trim().to_string()
            };
            t.release_tag_prefix = t.release_tag_prefix.trim().to_string();
            t.registry_path = {
                let p = t.registry_path.trim().trim_start_matches('/').to_string();
                if p.is_empty() {
                    "registry.json".into()
                } else {
                    p
                }
            };
            t.token = t.token.trim().to_string();
            if t.id.trim().is_empty() {
                t.id = format!("{}-{}-{}", t.provider, t.owner, idx + 1);
            }
            if t.name.trim().is_empty() {
                t.name = format!(
                    "{} ({}/{})",
                    if t.provider == "gitee" {
                        "Gitee"
                    } else {
                        "GitHub"
                    },
                    t.owner,
                    t.repo
                );
            }
            t
        })
        .collect();

    let path = publisher_config_file();
    let text = serde_json::to_string_pretty(&config)
        .map_err(|e| format!("序列化发布器配置失败: {e}"))?;
    crate::atomic_write_file(&path, &text)?;
    Ok(config)
}

pub fn registry_raw_url(target: &PublisherTarget) -> String {
    let path = {
        let p = target.registry_path.trim().trim_start_matches('/');
        if p.is_empty() {
            "registry.json"
        } else {
            p
        }
    };
    if target.provider.eq_ignore_ascii_case("gitee") {
        format!(
            "https://gitee.com/{}/{}/raw/{}/{}",
            target.owner.trim(),
            target.repo.trim(),
            if target.branch.trim().is_empty() {
                "main"
            } else {
                target.branch.trim()
            },
            path
        )
    } else {
        format!(
            "https://raw.githubusercontent.com/{}/{}/{}/{}",
            target.owner.trim(),
            target.repo.trim(),
            if target.branch.trim().is_empty() {
                "main"
            } else {
                target.branch.trim()
            },
            path
        )
    }
}

pub(crate) fn build_http_client() -> Result<Client, String> {
    let settings = crate::app_settings::get_settings();
    let mut builder = Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent("DevTools-Plugin-Publisher/2.0");

    let proxy_str = settings.http_proxy.trim();
    if !proxy_str.is_empty() {
        if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
            builder = builder.proxy(proxy);
        }
    }

    builder
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))
}

// ---- Pure-Rust Base64 Encode/Decode for GitHub/Gitee Contents API ----

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    if cleaned.len() % 4 != 0 {
        return Err("Base64 长度非法".into());
    }

    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    for chunk in cleaned.chunks_exact(4) {
        let a = val(chunk[0]).ok_or_else(|| "Base64 字符非法".to_string())?;
        let b = val(chunk[1]).ok_or_else(|| "Base64 字符非法".to_string())?;
        let c = if chunk[2] == b'=' {
            None
        } else {
            Some(val(chunk[2]).ok_or_else(|| "Base64 字符非法".to_string())?)
        };
        let d = if chunk[3] == b'=' {
            None
        } else {
            Some(val(chunk[3]).ok_or_else(|| "Base64 字符非法".to_string())?)
        };

        out.push((a << 2) | (b >> 4));
        if let Some(cv) = c {
            out.push(((b & 0x0F) << 4) | (cv >> 2));
            if let Some(dv) = d {
                out.push(((cv & 0x03) << 6) | dv);
            }
        }
    }
    Ok(out)
}

fn build_multipart_file_body(
    boundary: &str,
    token: &str,
    file_name: &str,
    file_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(file_bytes.len() + 512);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"access_token\"\r\n\r\n{token}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

// ---- Registry JSON Incremental Merge ----

pub fn merge_registry_entry_multi(
    existing_raw: Option<&str>,
    repo_display_name: &str,
    plugin: &PluginRecord,
    platform_keys: &[String],
    download_url: &str,
    sha256: Option<&str>,
    changelog: Option<&str>,
) -> Result<String, String> {
    let mut root: Value = match existing_raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => serde_json::from_str(raw)
            .map_err(|e| format!("远端 registry.json 解析失败: {e}"))?,
        None => json!({
            "schemaVersion": 1,
            "name": repo_display_name,
            "description": "DevTools 插件市场索引",
            "plugins": []
        }),
    };

    if !root.is_object() {
        return Err("远端 registry.json 根节点必须是 JSON 对象".into());
    }
    let root_obj = root.as_object_mut().unwrap();
    if !root_obj.contains_key("schemaVersion") {
        root_obj.insert("schemaVersion".into(), json!(1));
    }
    if !root_obj.contains_key("name") {
        root_obj.insert("name".into(), json!(repo_display_name));
    }
    let plugins_arr = root_obj
        .entry("plugins")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| "registry.json 中的 plugins 字段必须是数组".to_string())?;

    let open_source = plugin.open_source.unwrap_or(false);
    let distribution = plugin
        .distribution
        .clone()
        .unwrap_or_else(|| "precompiled".into());

    let mut found_idx = None;
    for (idx, item) in plugins_arr.iter().enumerate() {
        if item.get("id").and_then(|v| v.as_str()) == Some(&plugin.id) {
            found_idx = Some(idx);
            break;
        }
    }

    let entry = if let Some(idx) = found_idx {
        plugins_arr[idx].as_object_mut().unwrap()
    } else {
        plugins_arr.push(json!({ "id": plugin.id }));
        plugins_arr.last_mut().unwrap().as_object_mut().unwrap()
    };

    entry.insert("id".into(), json!(plugin.id));
    entry.insert("name".into(), json!(plugin.name));
    entry.insert("version".into(), json!(plugin.version));
    entry.insert("description".into(), json!(plugin.description));
    entry.insert("author".into(), json!(plugin.author));
    entry.insert("category".into(), json!(plugin.category));
    if let Some(icon) = plugin.icon.as_deref().filter(|s| !s.is_empty()) {
        entry.insert("icon".into(), json!(icon));
    }
    entry.insert("kind".into(), json!(plugin.kind));
    entry.insert("openSource".into(), json!(open_source));
    entry.insert("distribution".into(), json!(distribution));
    if let Some(hp) = plugin.homepage.as_deref().filter(|s| !s.is_empty()) {
        entry.insert("homepage".into(), json!(hp));
    }
    if let Some(repo) = plugin.repo_url.as_deref().filter(|s| !s.is_empty()) {
        entry.insert("repoUrl".into(), json!(repo));
    }
    if !plugin.tags.is_empty() {
        entry.insert("tags".into(), json!(plugin.tags));
    }
    if let Some(cl) = changelog.map(str::trim).filter(|s| !s.is_empty()) {
        entry.insert("changelog".into(), json!(cl));
    }

    let mut platforms: Vec<String> = {
        let downloads_obj = entry
            .entry("downloads")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| "registry.json 条目的 downloads 字段必须是对象".to_string())?;
        for pk in platform_keys {
            downloads_obj.insert(pk.clone(), json!(download_url));
        }

        if downloads_obj.contains_key("*") {
            vec!["*".into()]
        } else {
            let mut keys: Vec<String> = downloads_obj.keys().cloned().collect();
            keys.sort();
            keys
        }
    };

    if let Some(hash) = sha256.map(str::trim).filter(|s| !s.is_empty()) {
        let checksums_obj = entry
            .entry("checksums")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or_else(|| "registry.json 条目的 checksums 字段必须是对象".to_string())?;
        let lower = hash.to_ascii_lowercase();
        for pk in platform_keys {
            checksums_obj.insert(pk.clone(), json!(lower));
        }
    }

    if platforms.is_empty() {
        platforms = platform_keys.to_vec();
    }
    entry.insert("platforms".into(), json!(platforms));

    serde_json::to_string_pretty(&root).map_err(|e| format!("序列化 registry.json 失败: {e}"))
}

pub fn merge_registry_entry(
    existing_raw: Option<&str>,
    repo_display_name: &str,
    plugin: &PluginRecord,
    platform_key: &str,
    download_url: &str,
    sha256: Option<&str>,
    changelog: Option<&str>,
) -> Result<String, String> {
    merge_registry_entry_multi(
        existing_raw,
        repo_display_name,
        plugin,
        &[platform_key.to_string()],
        download_url,
        sha256,
        changelog,
    )
}

// ---- GitHub REST API ----

fn github_publish_asset(
    client: &Client,
    target: &PublisherTarget,
    tag: &str,
    release_name: &str,
    changelog: &str,
    file_name: &str,
    file_bytes: &[u8],
) -> Result<(String, String), String> {
    let base = format!(
        "https://api.github.com/repos/{}/{}",
        target.owner, target.repo
    );

    // 1. Get existing release by tag, or create one
    let get_resp = client
        .get(format!("{base}/releases/tags/{tag}"))
        .bearer_auth(&target.token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("查询 GitHub Release 失败: {e}"))?;

    let release_json: Value = if get_resp.status().is_success() {
        get_resp
            .json()
            .map_err(|e| format!("解析 GitHub Release 响应失败: {e}"))?
    } else {
        let create_resp = client
            .post(format!("{base}/releases"))
            .bearer_auth(&target.token)
            .header("Accept", "application/vnd.github+json")
            .json(&json!({
                "tag_name": tag,
                "target_commitish": target.branch,
                "name": release_name,
                "body": changelog,
                "draft": false,
                "prerelease": false
            }))
            .send()
            .map_err(|e| format!("创建 GitHub Release 失败: {e}"))?;
        if !create_resp.status().is_success() {
            let status = create_resp.status();
            let text = create_resp.text().unwrap_or_default();
            return Err(format!("创建 GitHub Release 失败 (HTTP {status}): {text}"));
        }
        create_resp
            .json()
            .map_err(|e| format!("解析 GitHub Release 创建结果失败: {e}"))?
    };

    let release_html_url = release_json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // 2. Delete existing asset with the same filename if present
    if let Some(assets) = release_json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            if asset.get("name").and_then(|v| v.as_str()) == Some(file_name) {
                if let Some(asset_id) = asset.get("id").and_then(|v| v.as_u64()) {
                    let _ = client
                        .delete(format!("{base}/releases/assets/{asset_id}"))
                        .bearer_auth(&target.token)
                        .header("Accept", "application/vnd.github+json")
                        .send();
                }
            }
        }
    }

    // 3. Upload asset
    let upload_url_tmpl = release_json
        .get("upload_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "GitHub Release 未返回 upload_url".to_string())?;
    let upload_base = upload_url_tmpl.split('{').next().unwrap_or(upload_url_tmpl);
    let upload_url = format!("{upload_base}?name={file_name}");

    let up_resp = client
        .post(&upload_url)
        .bearer_auth(&target.token)
        .header("Accept", "application/vnd.github+json")
        .header("Content-Type", "application/octet-stream")
        .body(file_bytes.to_vec())
        .send()
        .map_err(|e| format!("上传 GitHub Release 附件失败: {e}"))?;

    if !up_resp.status().is_success() {
        let status = up_resp.status();
        let text = up_resp.text().unwrap_or_default();
        return Err(format!("上传 GitHub Release 附件失败 (HTTP {status}): {text}"));
    }

    let up_json: Value = up_resp
        .json()
        .map_err(|e| format!("解析 GitHub 附件响应失败: {e}"))?;
    let download_url = up_json
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "GitHub 附件未返回 browser_download_url".to_string())?
        .to_string();

    Ok((release_html_url, download_url))
}

fn github_get_file(
    client: &Client,
    target: &PublisherTarget,
    file_path: &str,
) -> Result<Option<(String, String)>, String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/contents/{}?ref={}",
        target.owner, target.repo, file_path, target.branch
    );
    let resp = client
        .get(&url)
        .bearer_auth(&target.token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("读取 GitHub {file_path} 失败: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("读取 GitHub {file_path} 失败 (HTTP {status}): {text}"));
    }
    let json: Value = resp
        .json()
        .map_err(|e| format!("解析 GitHub 文件响应失败: {e}"))?;
    let sha = json
        .get("sha")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let content_b64 = json
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bytes = base64_decode(content_b64)?;
    let content = String::from_utf8(bytes)
        .map_err(|e| format!("GitHub {file_path} 不是有效 UTF-8: {e}"))?;
    Ok(Some((sha, content)))
}

fn github_put_file(
    client: &Client,
    target: &PublisherTarget,
    file_path: &str,
    content: &str,
    sha: Option<&str>,
    commit_message: &str,
) -> Result<(), String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/contents/{}",
        target.owner, target.repo, file_path
    );
    let mut payload = json!({
        "message": commit_message,
        "content": base64_encode(content.as_bytes()),
        "branch": target.branch
    });
    if let Some(s) = sha.filter(|s| !s.is_empty()) {
        payload
            .as_object_mut()
            .unwrap()
            .insert("sha".into(), json!(s));
    }

    let resp = client
        .put(&url)
        .bearer_auth(&target.token)
        .header("Accept", "application/vnd.github+json")
        .json(&payload)
        .send()
        .map_err(|e| format!("更新 GitHub {file_path} 失败: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("更新 GitHub {file_path} 失败 (HTTP {status}): {text}"));
    }
    Ok(())
}

// ---- Gitee v5 REST API ----

fn gitee_publish_asset(
    client: &Client,
    target: &PublisherTarget,
    tag: &str,
    release_name: &str,
    changelog: &str,
    file_name: &str,
    file_bytes: &[u8],
) -> Result<(String, String), String> {
    let base = format!(
        "https://gitee.com/api/v5/repos/{}/{}",
        target.owner, target.repo
    );

    // 1. Get existing release by tag (verify it has a numeric `id`; Gitee may return 200 with empty body)
    let get_resp = client
        .get(format!("{base}/releases/tags/{tag}"))
        .query(&[("access_token", &target.token)])
        .send()
        .map_err(|e| format!("查询 Gitee Release 失败: {e}"))?;

    let existing_release = if get_resp.status().is_success() {
        get_resp
            .json::<Value>()
            .ok()
            .filter(|v| v.get("id").and_then(|id| id.as_u64()).is_some())
    } else {
        None
    };

    let release_json: Value = if let Some(rel) = existing_release {
        rel
    } else {
        let create_resp = client
            .post(format!("{base}/releases"))
            .json(&json!({
                "access_token": target.token,
                "tag_name": tag,
                "target_commitish": target.branch,
                "name": release_name,
                "body": if changelog.trim().is_empty() { release_name } else { changelog },
                "prerelease": false
            }))
            .send()
            .map_err(|e| format!("创建 Gitee Release 失败: {e}"))?;
        if !create_resp.status().is_success() {
            let status = create_resp.status();
            let text = create_resp.text().unwrap_or_default();
            return Err(format!("创建 Gitee Release 失败 (HTTP {status}): {text}"));
        }
        create_resp
            .json()
            .map_err(|e| format!("解析 Gitee Release 创建结果失败: {e}"))?
    };

    let release_id = release_json
        .get("id")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "Gitee Release 未返回 id".to_string())?;
    let release_html_url = release_json
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "https://gitee.com/{}/{}/releases/tag/{tag}",
                target.owner, target.repo
            )
        });

    // 2. Delete existing attachment with the same filename if present
    if let Some(assets) = release_json.get("assets").and_then(|v| v.as_array()) {
        for asset in assets {
            if asset.get("name").and_then(|v| v.as_str()) == Some(file_name) {
                if let Some(attach_id) = asset.get("id").and_then(|v| v.as_u64()) {
                    let _ = client
                        .delete(format!("{base}/releases/{release_id}/attach_files/{attach_id}"))
                        .query(&[("access_token", &target.token)])
                        .send();
                }
            }
        }
    }

    // 3. Upload attachment via multipart/form-data
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let boundary = format!("----DevToolsBoundary{nonce}");
    let body = build_multipart_file_body(&boundary, &target.token, file_name, file_bytes);

    let up_resp = client
        .post(format!("{base}/releases/{release_id}/attach_files"))
        .query(&[("access_token", &target.token)])
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .map_err(|e| format!("上传 Gitee Release 附件失败: {e}"))?;

    if !up_resp.status().is_success() {
        let status = up_resp.status();
        let text = up_resp.text().unwrap_or_default();
        return Err(format!("上传 Gitee Release 附件失败 (HTTP {status}): {text}"));
    }

    let up_json: Value = up_resp
        .json()
        .map_err(|e| format!("解析 Gitee 附件响应失败: {e}"))?;
    let download_url = up_json
        .get("browser_download_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "https://gitee.com/{}/{}/releases/download/{tag}/{file_name}",
                target.owner, target.repo
            )
        });

    Ok((release_html_url, download_url))
}

fn gitee_get_file(
    client: &Client,
    target: &PublisherTarget,
    file_path: &str,
) -> Result<Option<(String, String)>, String> {
    let url = format!(
        "https://gitee.com/api/v5/repos/{}/{}/contents/{}",
        target.owner, target.repo, file_path
    );
    let resp = client
        .get(&url)
        .query(&[
            ("access_token", target.token.as_str()),
            ("ref", target.branch.as_str()),
        ])
        .send()
        .map_err(|e| format!("读取 Gitee {file_path} 失败: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("读取 Gitee {file_path} 失败 (HTTP {status}): {text}"));
    }
    let json: Value = resp
        .json()
        .map_err(|e| format!("解析 Gitee 文件响应失败: {e}"))?;
    let sha = json
        .get("sha")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let content_b64 = json
        .get("content")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bytes = base64_decode(content_b64)?;
    let content = String::from_utf8(bytes)
        .map_err(|e| format!("Gitee {file_path} 不是有效 UTF-8: {e}"))?;
    Ok(Some((sha, content)))
}

fn gitee_put_file(
    client: &Client,
    target: &PublisherTarget,
    file_path: &str,
    content: &str,
    sha: Option<&str>,
    commit_message: &str,
) -> Result<(), String> {
    let url = format!(
        "https://gitee.com/api/v5/repos/{}/{}/contents/{}",
        target.owner, target.repo, file_path
    );
    let b64 = base64_encode(content.as_bytes());
    let resp = if let Some(s) = sha.filter(|s| !s.is_empty()) {
        client
            .put(&url)
            .json(&json!({
                "access_token": target.token,
                "content": b64,
                "sha": s,
                "message": commit_message,
                "branch": target.branch
            }))
            .send()
            .map_err(|e| format!("更新 Gitee {file_path} 失败: {e}"))?
    } else {
        client
            .post(&url)
            .json(&json!({
                "access_token": target.token,
                "content": b64,
                "message": commit_message,
                "branch": target.branch
            }))
            .send()
            .map_err(|e| format!("创建 Gitee {file_path} 失败: {e}"))?
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("写入 Gitee {file_path} 失败 (HTTP {status}): {text}"));
    }
    Ok(())
}

// ---- Main Publish Orchestrator ----

pub(crate) fn publish_to_single_target_multi(
    client: &Client,
    target: &PublisherTarget,
    plugin: &PluginRecord,
    pkg: &PluginPackageResult,
    file_name: &str,
    file_bytes: &[u8],
    platform_keys: &[String],
    changelog: &str,
    create_release: bool,
) -> PublishTargetResult {
    let raw_url = registry_raw_url(target);
    let is_gitee = target.provider.eq_ignore_ascii_case("gitee");

    if target.token.trim().is_empty() {
        return PublishTargetResult {
            target_id: target.id.clone(),
            target_name: target.name.clone(),
            provider: target.provider.clone(),
            ok: false,
            message: "未配置访问令牌 (Token)，请先在「发布配置」中填写".into(),
            release_url: None,
            download_url: None,
            registry_raw_url: Some(raw_url),
            sha256: pkg.sha256.clone(),
        };
    }

    let tag = format!("{}{}-{}", target.release_tag_prefix, plugin.id, plugin.version);
    let release_name = format!("{} v{}", plugin.name, plugin.version);
    let registry_path = if target.registry_path.trim().is_empty() {
        "registry.json"
    } else {
        target.registry_path.trim().trim_start_matches('/')
    };

    let res: Result<(String, String), String> = (|| {
        if !create_release {
            return Err("当前版本要求开启创建/更新 Release 以托管 .dtplugin 附件".into());
        }

        let (release_url, download_url) = if is_gitee {
            gitee_publish_asset(
                client,
                target,
                &tag,
                &release_name,
                changelog,
                file_name,
                file_bytes,
            )?
        } else {
            github_publish_asset(
                client,
                target,
                &tag,
                &release_name,
                changelog,
                file_name,
                file_bytes,
            )?
        };

        let existing = if is_gitee {
            gitee_get_file(client, target, registry_path)?
        } else {
            github_get_file(client, target, registry_path)?
        };

        let (existing_sha, existing_content) = match existing {
            Some((s, c)) => (Some(s), Some(c)),
            None => (None, None),
        };

        let merged_registry = merge_registry_entry_multi(
            existing_content.as_deref(),
            &target.name,
            plugin,
            platform_keys,
            &download_url,
            pkg.sha256.as_deref(),
            Some(changelog),
        )?;

        let commit_msg = format!(
            "chore(registry): publish {} v{} ({})",
            plugin.id,
            plugin.version,
            platform_keys.join(",")
        );

        if is_gitee {
            gitee_put_file(
                client,
                target,
                registry_path,
                &merged_registry,
                existing_sha.as_deref(),
                &commit_msg,
            )?;
        } else {
            github_put_file(
                client,
                target,
                registry_path,
                &merged_registry,
                existing_sha.as_deref(),
                &commit_msg,
            )?;
        }

        Ok((release_url, download_url))
    })();

    match res {
        Ok((release_url, download_url)) => PublishTargetResult {
            target_id: target.id.clone(),
            target_name: target.name.clone(),
            provider: target.provider.clone(),
            ok: true,
            message: format!("已发布 v{} 并同步更新 {}", plugin.version, registry_path),
            release_url: Some(release_url),
            download_url: Some(download_url),
            registry_raw_url: Some(raw_url),
            sha256: pkg.sha256.clone(),
        },
        Err(err) => PublishTargetResult {
            target_id: target.id.clone(),
            target_name: target.name.clone(),
            provider: target.provider.clone(),
            ok: false,
            message: err,
            release_url: None,
            download_url: None,
            registry_raw_url: Some(raw_url),
            sha256: pkg.sha256.clone(),
        },
    }
}

pub(crate) fn publish_to_single_target(
    client: &Client,
    target: &PublisherTarget,
    plugin: &PluginRecord,
    pkg: &PluginPackageResult,
    file_name: &str,
    file_bytes: &[u8],
    platform_key: &str,
    changelog: &str,
    create_release: bool,
) -> PublishTargetResult {
    publish_to_single_target_multi(
        client,
        target,
        plugin,
        pkg,
        file_name,
        file_bytes,
        &[platform_key.to_string()],
        changelog,
        create_release,
    )
}

pub fn publish_plugin(req: PublishRequest) -> Result<Vec<PublishTargetResult>, String> {
    let plugin = plugin_host::list_plugins()
        .into_iter()
        .find(|p| p.id == req.plugin_id)
        .ok_or_else(|| format!("未找到插件: {}", req.plugin_id))?;

    let config = get_publisher_config();
    let targets: Vec<PublisherTarget> = config
        .targets
        .into_iter()
        .filter(|t| req.target_ids.contains(&t.id))
        .collect();

    if targets.is_empty() {
        return Err("请至少选择一个发布目标（GitHub / Gitee）".into());
    }

    let pkg = plugin_market::package_plugin(&req.plugin_id)?;
    let pkg_path = Path::new(&pkg.output_path);
    let file_name = pkg_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| "无法读取打包文件名".to_string())?;
    let file_bytes = fs::read(pkg_path).map_err(|e| format!("读取打包文件失败: {e}"))?;

    let valid_selected: Vec<String> = req
        .platforms
        .into_iter()
        .map(|p| p.trim().to_ascii_lowercase())
        .filter(|p| matches!(p.as_str(), "windows" | "macos" | "linux"))
        .collect();

    let platform_keys: Vec<String> = if !valid_selected.is_empty() {
        valid_selected
    } else if req.universal_platform || file_name.contains("-universal.dtplugin") {
        vec!["windows".into(), "macos".into(), "linux".into()]
    } else {
        vec![current_os_name().to_string()]
    };

    let changelog = req.changelog.as_deref().unwrap_or("");
    let client = build_http_client()?;

    let results = targets
        .iter()
        .map(|target| {
            publish_to_single_target_multi(
                &client,
                target,
                &plugin,
                &pkg,
                &file_name,
                &file_bytes,
                &platform_keys,
                changelog,
                req.create_release,
            )
        })
        .collect();

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plugin() -> PluginRecord {
        PluginRecord {
            manifest_version: 2,
            id: "com.demo.hello".into(),
            name: "Hello Plugin".into(),
            version: "1.2.0".into(),
            description: "Demo".into(),
            author: "Tester".into(),
            kind: "hybrid".into(),
            category: "效率工具".into(),
            builtin: false,
            enabled: true,
            icon: Some("puzzle".into()),
            order: 100,
            nav_label: None,
            ui: None,
            platforms: vec!["windows".into()],
            supported_on_current_os: true,
            current_os: "windows".into(),
            tags: vec!["demo".into()],
            permissions: vec![],
            entry_command: None,
            entry_commands: None,
            persistent: false,
            auto_start: false,
            actions: vec![],
            settings_schema: vec![],
            plugin_dir: None,
            open_source: Some(false),
            distribution: Some("precompiled".into()),
            homepage: None,
            repo_url: None,
        }
    }

    #[test]
    fn registry_raw_url_formats_github_and_gitee() {
        let gh = PublisherTarget {
            id: "gh".into(),
            name: "GH".into(),
            provider: "github".into(),
            owner: "octo".into(),
            repo: "devtools-plugins".into(),
            branch: "main".into(),
            token: "".into(),
            release_tag_prefix: "v".into(),
            registry_path: "registry.json".into(),
            enabled: true,
        };
        assert_eq!(
            registry_raw_url(&gh),
            "https://raw.githubusercontent.com/octo/devtools-plugins/main/registry.json"
        );

        let gitee = PublisherTarget {
            provider: "gitee".into(),
            branch: "master".into(),
            ..gh
        };
        assert_eq!(
            registry_raw_url(&gitee),
            "https://gitee.com/octo/devtools-plugins/raw/master/registry.json"
        );
    }

    #[test]
    fn merge_registry_entry_preserves_other_plugins_and_platforms() {
        let existing = r#"{
            "schemaVersion": 1,
            "name": "Official",
            "plugins": [
                {
                    "id": "other.plugin",
                    "name": "Other",
                    "version": "1.0.0",
                    "downloads": { "*": "https://example.com/other.dtplugin" }
                },
                {
                    "id": "com.demo.hello",
                    "name": "Hello Plugin",
                    "version": "1.1.0",
                    "downloads": { "macos": "https://example.com/hello-mac.dtplugin" },
                    "checksums": { "macos": "aaa" }
                }
            ]
        }"#;

        let merged = merge_registry_entry(
            Some(existing),
            "Official",
            &sample_plugin(),
            "windows",
            "https://example.com/hello-win.dtplugin",
            Some("ABCDEF"),
            Some("Add Windows build"),
        )
        .unwrap();

        let val: Value = serde_json::from_str(&merged).unwrap();
        let plugins = val["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 2);
        let hello = &plugins[1];
        assert_eq!(hello["version"], "1.2.0");
        assert_eq!(hello["changelog"], "Add Windows build");
        assert_eq!(
            hello["downloads"]["macos"],
            "https://example.com/hello-mac.dtplugin"
        );
        assert_eq!(
            hello["downloads"]["windows"],
            "https://example.com/hello-win.dtplugin"
        );
        assert_eq!(hello["checksums"]["windows"], "abcdef");
    }

    #[test]
    fn base64_roundtrip_works() {
        let sample = "你好 DevTools! 12345";
        let encoded = base64_encode(sample.as_bytes());
        let decoded = base64_decode(&encoded).unwrap();
        assert_eq!(String::from_utf8(decoded).unwrap(), sample);
    }

    #[test]
    fn multipart_body_contains_token_and_filename() {
        let body = build_multipart_file_body("BND", "tok123", "demo.dtplugin", b"ZIPDATA");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"access_token\"\r\n\r\ntok123"));
        assert!(text.contains("filename=\"demo.dtplugin\""));
        assert!(text.contains("ZIPDATA"));
        assert!(text.contains("--BND--"));
    }
}
