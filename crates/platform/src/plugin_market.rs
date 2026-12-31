use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use devtools_core::{
    MarketFetchResult, MarketPluginItem, MarketSource, PluginPackageResult, PluginRecord,
};
use serde::Deserialize;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::plugin_host::{
    self, current_arch_name, current_os_name, list_plugins, mark_plugin_installed,
    plugins_root_dir, stop_persistent_worker,
};
use crate::{app_data_dir, open_directory};

fn market_sources_file() -> PathBuf {
    app_data_dir().join("market_sources.json")
}

pub fn packages_root_dir() -> PathBuf {
    app_data_dir().join("packages")
}

pub fn open_packages_dir() -> Result<(), String> {
    let dir = packages_root_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建插件打包目录失败: {e}"))?;
    open_directory(&dir.to_string_lossy())
}

fn is_remote_target(target: &str) -> bool {
    let lower = target.trim().to_ascii_lowercase();
    lower.starts_with("http:") || lower.starts_with("https:")
}

fn build_http_client() -> Result<reqwest::blocking::Client, String> {
    let settings = crate::app_settings::get_settings();
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(45))
        .user_agent("DevTools-Plugin-Marketplace/2.0");

    let proxy_str = settings.http_proxy.trim();
    if !proxy_str.is_empty() {
        if let Ok(proxy) = reqwest::Proxy::all(proxy_str) {
            builder = builder.proxy(proxy);
        }
    }

    builder
        .build()
        .map_err(|e| format!("初始化网络客户端失败: {e}"))
}

pub const OFFICIAL_GITEE_REGISTRY_URL: &str =
    "https://gitee.com/XiaoLangGittee/DevTools-Plugins/raw/main/registry.json";
pub const OFFICIAL_GITHUB_REGISTRY_URL: &str =
    "https://raw.githubusercontent.com/DuZunTianXia/DevTools-Plugins/main/registry.json";

/// Built-in official marketplace sources returned on first launch before the user
/// saves a custom `market_sources.json` (can still be toggled or deleted by the user).
/// Gitee is enabled by default for faster downloads in China.
pub fn default_official_market_sources() -> Vec<MarketSource> {
    vec![
        MarketSource {
            id: "gitee-official".into(),
            name: "DevTools 官方插件市场 (Gitee 国内镜像)".into(),
            url: OFFICIAL_GITEE_REGISTRY_URL.into(),
            enabled: true,
        },
        MarketSource {
            id: "github-official".into(),
            name: "DevTools 官方插件市场 (GitHub)".into(),
            url: OFFICIAL_GITHUB_REGISTRY_URL.into(),
            enabled: false,
        },
    ]
}

pub fn list_market_sources() -> Vec<MarketSource> {
    let path = market_sources_file();
    if path.is_file() {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(list) = serde_json::from_str::<Vec<MarketSource>>(&raw) {
                return list;
            }
        }
    }
    default_official_market_sources()
}

pub fn save_market_sources(sources: Vec<MarketSource>) -> Result<Vec<MarketSource>, String> {
    let cleaned: Vec<MarketSource> = sources
        .into_iter()
        .filter(|s| !s.url.trim().is_empty())
        .enumerate()
        .map(|(idx, mut s)| {
            if s.id.trim().is_empty() {
                s.id = format!("source-{}", idx + 1);
            }
            if s.name.trim().is_empty() {
                s.name = format!("插件源 #{}", idx + 1);
            }
            s.url = s.url.trim().to_string();
            s
        })
        .collect();

    let path = market_sources_file();
    let text = serde_json::to_string_pretty(&cleaned)
        .map_err(|e| format!("序列化市场源配置失败: {e}"))?;
    crate::atomic_write_file(&path, &text)?;
    Ok(cleaned)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MarketRegistryIndex {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    plugins: Vec<RawMarketPlugin>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMarketPlugin {
    id: String,
    name: String,
    #[serde(default = "default_version")]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_author")]
    author: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    platforms: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default = "default_true")]
    open_source: bool,
    #[serde(default)]
    distribution: Option<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    repo_url: Option<String>,
    #[serde(default)]
    changelog: Option<String>,
    #[serde(default)]
    downloads: HashMap<String, String>,
    #[serde(default)]
    checksums: HashMap<String, String>,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    sha256: Option<String>,
}

fn default_version() -> String {
    "1.0.0".into()
}
fn default_author() -> String {
    "Community".into()
}
fn default_category() -> String {
    "扩展工具".into()
}
fn default_kind() -> String {
    "hybrid".into()
}
fn default_true() -> bool {
    true
}

fn parse_version_parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split('.')
        .map(|seg| {
            let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse::<u64>().unwrap_or(0)
        })
        .collect()
}

pub fn is_newer_version(remote: &str, local: &str) -> bool {
    let r = parse_version_parts(remote);
    let l = parse_version_parts(local);
    let len = r.len().max(l.len());
    for i in 0..len {
        let rv = *r.get(i).unwrap_or(&0);
        let lv = *l.get(i).unwrap_or(&0);
        if rv > lv {
            return true;
        }
        if rv < lv {
            return false;
        }
    }
    false
}

fn normalize_platform(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "win" | "win32" | "win64" | "windows" => "windows".into(),
        "mac" | "macos" | "darwin" | "osx" => "macos".into(),
        "linux" | "unix" => "linux".into(),
        "*" | "all" | "any" => "*".into(),
        other => other.into(),
    }
}

fn resolve_download_for_source(source_url: &str, raw_url: &str) -> String {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() || is_remote_target(trimmed) || Path::new(trimmed).is_absolute() {
        return trimmed.to_string();
    }
    if is_remote_target(source_url) {
        if let Some(pos) = source_url.rfind('/') {
            let base = &source_url[..=pos];
            return format!("{}{}", base, trimmed.trim_start_matches("./"));
        }
        return trimmed.to_string();
    }
    let source_path = Path::new(source_url);
    if let Some(parent) = source_path.parent() {
        return parent
            .join(trimmed.trim_start_matches("./"))
            .to_string_lossy()
            .into_owned();
    }
    trimmed.to_string()
}

fn is_official_source(source: &MarketSource) -> bool {
    source.id == "gitee-official"
        || source.id == "github-official"
        || source.url.trim() == OFFICIAL_GITEE_REGISTRY_URL
        || source.url.trim() == OFFICIAL_GITHUB_REGISTRY_URL
}

pub fn fetch_market_plugins() -> MarketFetchResult {
    let sources = list_market_sources();
    let enabled_sources: Vec<MarketSource> = sources.into_iter().filter(|s| s.enabled).collect();
    let sources_checked = enabled_sources.len();

    let installed_map: HashMap<String, String> = list_plugins()
        .into_iter()
        .map(|p| (p.id, p.version))
        .collect();

    let cur_os = current_os_name();
    let mut merged: BTreeMap<String, (bool, MarketPluginItem)> = BTreeMap::new();
    let mut errors: Vec<String> = Vec::new();
    let client_res = build_http_client();

    for source in enabled_sources {
        let source_is_official = is_official_source(&source);
        let raw_text = if is_remote_target(&source.url) {
            match &client_res {
                Ok(client) => match client.get(&source.url).send() {
                    Ok(resp) => {
                        if !resp.status().is_success() {
                            errors.push(format!(
                                "市场源「{}」请求失败 (HTTP {})",
                                source.name,
                                resp.status()
                            ));
                            continue;
                        }
                        match resp.text() {
                            Ok(t) => t,
                            Err(e) => {
                                errors.push(format!("读取市场源「{}」内容失败: {e}", source.name));
                                continue;
                            }
                        }
                    }
                    Err(e) => {
                        errors.push(format!("连接市场源「{}」失败: {e}", source.name));
                        continue;
                    }
                },
                Err(e) => {
                    errors.push(e.clone());
                    continue;
                }
            }
        } else {
            match fs::read_to_string(&source.url) {
                Ok(t) => t,
                Err(e) => {
                    errors.push(format!(
                        "读取本地市场索引「{}」({}) 失败: {e}",
                        source.name, source.url
                    ));
                    continue;
                }
            }
        };

        let index: MarketRegistryIndex = match serde_json::from_str(&raw_text) {
            Ok(idx) => idx,
            Err(e) => {
                errors.push(format!("解析市场源「{}」JSON 失败: {e}", source.name));
                continue;
            }
        };

        let display_source = index.name.unwrap_or_else(|| source.name.clone());

        for raw in index.plugins {
            let platforms: Vec<String> = if raw.platforms.is_empty() {
                vec!["windows".into(), "macos".into(), "linux".into()]
            } else {
                raw.platforms.iter().map(|p| normalize_platform(p)).collect()
            };

            let supported_on_current_os = platforms.iter().any(|p| p == "*" || p == cur_os);

            let resolved_raw = raw
                .downloads
                .get(cur_os)
                .or_else(|| raw.downloads.get("*"))
                .or_else(|| raw.downloads.get("all"))
                .or(raw.download_url.as_ref())
                .cloned();

            let resolved_download_url = resolved_raw
                .filter(|u| !u.trim().is_empty())
                .map(|u| resolve_download_for_source(&source.url, &u));

            let resolved_sha256 = raw
                .checksums
                .get(cur_os)
                .or_else(|| raw.checksums.get("*"))
                .or_else(|| raw.checksums.get("all"))
                .or(raw.sha256.as_ref())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty());

            let installed_version = installed_map.get(&raw.id).cloned();
            let has_update = installed_version
                .as_deref()
                .map(|local_v| is_newer_version(&raw.version, local_v))
                .unwrap_or(false);

            let item = MarketPluginItem {
                id: raw.id.clone(),
                name: raw.name,
                version: raw.version,
                description: raw.description,
                author: raw.author,
                category: raw.category,
                icon: raw.icon,
                kind: raw.kind,
                platforms,
                tags: raw.tags,
                open_source: raw.open_source,
                distribution: raw.distribution.or_else(|| {
                    Some(if raw.open_source {
                        "source".into()
                    } else {
                        "precompiled".into()
                    })
                }),
                homepage: raw.homepage,
                repo_url: raw.repo_url,
                changelog: raw.changelog,
                downloads: raw.downloads,
                checksums: raw.checksums,
                resolved_download_url,
                resolved_sha256,
                source_name: display_source.clone(),
                installed_version,
                has_update,
                supported_on_current_os,
            };

            let should_insert = match merged.get(&raw.id) {
                Some((existing_official, existing)) => {
                    if *existing_official && !source_is_official {
                        // Never allow a third-party source to hijack an official plugin ID
                        false
                    } else if source_is_official && !*existing_official {
                        true
                    } else {
                        is_newer_version(&item.version, &existing.version)
                    }
                }
                None => true,
            };
            if should_insert {
                merged.insert(raw.id, (source_is_official, item));
            }
        }
    }

    MarketFetchResult {
        sources_checked,
        plugins: merged.into_values().map(|(_, item)| item).collect(),
        errors,
    }
}

fn dir_belongs_to_other_plugin(dir: &Path, plugin_id: &str) -> bool {
    let manifest_path = dir.join("plugin.json");
    if !manifest_path.is_file() {
        return false;
    }
    let Ok(raw) = fs::read_to_string(&manifest_path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return false;
    };
    match val.get("id").and_then(|v| v.as_str()).map(str::trim) {
        Some(existing_id) if !existing_id.is_empty() => existing_id != plugin_id,
        _ => false,
    }
}

/// Resolve an installation directory that never collides with a different plugin ID
/// even when `sanitize_dir_name(id)` maps distinct IDs (e.g. `com.a.b` vs `com-a-b`)
/// to the same folder name.
fn resolve_install_dir(root: &Path, plugin_id: &str, existing_dir: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = existing_dir {
        return dir;
    }
    let base = root.join(sanitize_dir_name(plugin_id));
    if !base.exists() || !dir_belongs_to_other_plugin(&base, plugin_id) {
        return base;
    }
    let suffix = &sha256_hex(plugin_id.as_bytes())[..8];
    root.join(format!("{}-{suffix}", sanitize_dir_name(plugin_id)))
}

/// Three-phase rollback-safe directory replacement:
/// `target -> backup`, `staging -> target` (rolling back `backup -> target` on failure),
/// then remove `backup`.
fn atomic_swap_dir(root: &Path, staging_dir: &Path, target_dir: &Path, plugin_id: &str) -> Result<(), String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let backup_dir = root.join(format!(".backup-{}-{ts}", sanitize_dir_name(plugin_id)));
    let had_existing = target_dir.exists();

    if had_existing {
        fs::rename(target_dir, &backup_dir).map_err(|e| {
            let _ = fs::remove_dir_all(staging_dir);
            format!("暂存旧版本插件目录失败（请确认插件进程未占用文件）: {e}")
        })?;
    }

    let place_new = fs::rename(staging_dir, target_dir).or_else(|_| {
        copy_dir_recursive(staging_dir, target_dir)?;
        let _ = fs::remove_dir_all(staging_dir);
        Ok::<(), String>(())
    });

    if let Err(err) = place_new {
        let _ = fs::remove_dir_all(target_dir);
        if had_existing && backup_dir.exists() {
            let _ = fs::rename(&backup_dir, target_dir);
        }
        let _ = fs::remove_dir_all(staging_dir);
        return Err(format!("安装新版本插件失败（已自动回滚旧版本）: {err}"));
    }

    if had_existing && backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    Ok(())
}

fn sanitize_dir_name(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn is_safe_archive_path(rel: &Path) -> bool {
    if rel.is_absolute() {
        return false;
    }
    !rel.components()
        .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目标目录失败: {e}"))?;
    let entries = fs::read_dir(src).map_err(|e| format!("读取目录失败: {e}"))?;
    for entry in entries.flatten() {
        let s = entry.path();
        let d = dst.join(entry.file_name());
        if s.is_dir() {
            copy_dir_recursive(&s, &d)?;
        } else if s.is_file() {
            fs::copy(&s, &d).map_err(|e| format!("复制文件失败: {e}"))?;
        }
    }
    Ok(())
}

fn install_plugin_from_zip_bytes(bytes: &[u8]) -> Result<Vec<PluginRecord>, String> {
    let reader = Cursor::new(bytes);
    let mut archive =
        ZipArchive::new(reader).map_err(|e| format!("无法解压插件包（需要标准 .dtplugin 或 .zip 压缩包）: {e}"))?;

    // Locate plugin.json (at root or inside a single top-level folder)
    let mut manifest_entry_name: Option<String> = None;
    let mut strip_prefix = String::new();

    for i in 0..archive.len() {
        let file = archive
            .by_index(i)
            .map_err(|e| format!("读取压缩包条目失败: {e}"))?;
        let name = file.name().replace('\\', "/");
        if name == "plugin.json" {
            manifest_entry_name = Some(file.name().to_string());
            strip_prefix.clear();
            break;
        }
        let parts: Vec<&str> = name.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() == 2 && parts[1] == "plugin.json" && manifest_entry_name.is_none() {
            manifest_entry_name = Some(file.name().to_string());
            strip_prefix = format!("{}/", parts[0]);
        }
    }

    let manifest_name = manifest_entry_name
        .ok_or_else(|| "插件包中未找到 plugin.json 清单文件，请确认压缩包结构正确".to_string())?;

    let manifest_raw = {
        let mut mf = archive
            .by_name(&manifest_name)
            .map_err(|e| format!("读取 plugin.json 失败: {e}"))?;
        let mut buf = String::new();
        mf.read_to_string(&mut buf)
            .map_err(|e| format!("解析 plugin.json 文本失败: {e}"))?;
        buf
    };

    let manifest_json: serde_json::Value = serde_json::from_str(&manifest_raw)
        .map_err(|e| format!("plugin.json 格式非法: {e}"))?;

    let plugin_id = manifest_json
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "plugin.json 缺少有效的 id 字段".to_string())?
        .to_string();

    // Stop any running persistent daemon for this plugin before replacing files
    stop_persistent_worker(&plugin_id);

    // Reuse existing install directory if updating an already-installed plugin
    let root = plugins_root_dir();
    fs::create_dir_all(&root).map_err(|e| format!("创建插件根目录失败: {e}"))?;

    let existing_dir = list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .and_then(|p| p.plugin_dir)
        .map(PathBuf::from);

    let target_dir = resolve_install_dir(&root, &plugin_id, existing_dir);

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let staging_dir = root.join(format!(".staging-{}-{}", sanitize_dir_name(&plugin_id), ts));
    fs::create_dir_all(&staging_dir).map_err(|e| format!("创建临时解压目录失败: {e}"))?;

    let extract_result: Result<(), String> = (|| {
        for i in 0..archive.len() {
            let mut file = archive
                .by_index(i)
                .map_err(|e| format!("解压条目失败: {e}"))?;
            let raw_name = file.name().replace('\\', "/");

            let rel_str = if !strip_prefix.is_empty() {
                match raw_name.strip_prefix(&strip_prefix) {
                    Some(rest) => rest,
                    None => continue,
                }
            } else {
                raw_name.as_str()
            };

            let rel_str = rel_str.trim_start_matches('/');
            if rel_str.is_empty() {
                continue;
            }

            let rel_path = Path::new(rel_str);
            if !is_safe_archive_path(rel_path) {
                return Err(format!("插件包包含不安全路径: {rel_str}"));
            }

            let out_path = staging_dir.join(rel_path);
            if file.is_dir() || raw_name.ends_with('/') {
                fs::create_dir_all(&out_path)
                    .map_err(|e| format!("创建目录 {} 失败: {e}", out_path.display()))?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("创建父目录失败: {e}"))?;
                }
                let mut out_file = fs::File::create(&out_path)
                    .map_err(|e| format!("写入文件 {} 失败: {e}", out_path.display()))?;
                std::io::copy(&mut file, &mut out_file)
                    .map_err(|e| format!("解压写入 {} 失败: {e}", out_path.display()))?;

                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if rel_str.starts_with("bin/") {
                        let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(0o755));
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(e) = extract_result {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(e);
    }

    // Three-phase rollback-safe swap: target -> backup, staging -> target, delete backup
    atomic_swap_dir(&root, &staging_dir, &target_dir, &plugin_id)?;

    mark_plugin_installed(&plugin_id)?;
    Ok(list_plugins())
}

/// Pure-Rust FIPS 180-4 SHA-256 hex digest (zero external dependencies).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((data.len() + 9 + 63) & !63);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

pub fn verify_sha256(bytes: &[u8], expected: Option<&str>) -> Result<(), String> {
    let Some(exp) = expected.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    let normalized = exp
        .strip_prefix("sha256:")
        .or_else(|| exp.strip_prefix("SHA256:"))
        .unwrap_or(exp)
        .trim()
        .to_ascii_lowercase();
    let actual = sha256_hex(bytes);
    if actual != normalized {
        return Err(format!(
            "插件包 SHA-256 校验失败：期望 {normalized}，实际 {actual}"
        ));
    }
    Ok(())
}

pub fn install_plugin_from_url(
    url: &str,
    expected_sha256: Option<&str>,
) -> Result<Vec<PluginRecord>, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("请提供插件包下载地址或本地文件路径".into());
    }
    if !is_remote_target(trimmed) {
        let cleaned = trimmed.trim_matches('"').trim_matches('\'');
        let path = Path::new(cleaned);
        if !path.is_file() {
            return Err(format!("未找到本地插件包文件: {}", path.display()));
        }
        let bytes = fs::read(path).map_err(|e| format!("读取本地插件包失败: {e}"))?;
        verify_sha256(&bytes, expected_sha256)?;
        return install_plugin_from_zip_bytes(&bytes);
    }

    let client = build_http_client()?;
    let resp = client
        .get(trimmed)
        .send()
        .map_err(|e| format!("下载插件包失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("下载插件包失败，服务端返回状态码 {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .map_err(|e| format!("读取插件包下载流失败: {e}"))?;

    verify_sha256(&bytes, expected_sha256)?;
    install_plugin_from_zip_bytes(&bytes)
}

pub fn install_plugin_from_local_package(file_path: &str) -> Result<Vec<PluginRecord>, String> {
    let cleaned = file_path.trim().trim_matches('"').trim_matches('\'');
    if cleaned.is_empty() {
        return Err("请提供本地 .dtplugin 或 .zip 文件路径".into());
    }
    let path = Path::new(cleaned);
    if !path.is_file() {
        return Err(format!("未找到本地插件包文件: {}", path.display()));
    }
    let bytes = fs::read(path).map_err(|e| format!("读取本地插件包失败: {e}"))?;
    install_plugin_from_zip_bytes(&bytes)
}

fn add_dir_to_zip(
    zip: &mut ZipWriter<fs::File>,
    src_dir: &Path,
    zip_prefix: &str,
    options: SimpleFileOptions,
) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(src_dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let zip_path = if zip_prefix.is_empty() {
            name.clone()
        } else {
            format!("{zip_prefix}/{name}")
        };
        if path.is_dir() {
            add_dir_to_zip(zip, &path, &zip_path, options)?;
        } else if path.is_file() {
            let data = fs::read(&path)
                .map_err(|e| format!("读取待打包文件 {} 失败: {e}", path.display()))?;
            zip.start_file(&zip_path, options)
                .map_err(|e| format!("写入压缩包条目 {zip_path} 失败: {e}"))?;
            zip.write_all(&data)
                .map_err(|e| format!("写入压缩包数据 {zip_path} 失败: {e}"))?;
        }
    }
    Ok(())
}

/// Package an installed plugin into a ready-to-distribute closed-source `.dtplugin` bundle.
/// Only includes rewritten `plugin.json` (`openSource: false`, `distribution: "precompiled"`),
/// `ui/`, `assets/`, and compiled `bin/<exe>` — strictly excluding `src/`, `Cargo.toml`, and `target/`.
pub fn package_plugin(plugin_id: &str) -> Result<PluginPackageResult, String> {
    let plugin = list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;

    let plugin_dir_str = plugin
        .plugin_dir
        .as_deref()
        .ok_or_else(|| "插件缺少本地目录".to_string())?;
    let plugin_dir = Path::new(plugin_dir_str);

    // If this is a Rust source plugin, ensure the Release binary is built first
    let has_cargo = plugin_dir.join("Cargo.toml").is_file();
    let cur_os = current_os_name();

    let mut manifest_val: serde_json::Value = {
        let raw = fs::read_to_string(plugin_dir.join("plugin.json"))
            .map_err(|e| format!("读取 plugin.json 失败: {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("解析 plugin.json 失败: {e}"))?
    };

    let mut binary_to_pack: Option<(PathBuf, String)> = None;

    // Resolve entry command for current OS
    let resolved_entry: Option<Vec<String>> = manifest_val
        .get("entryCommands")
        .and_then(|v| v.get(cur_os).or_else(|| v.get("*")))
        .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
        .or_else(|| {
            manifest_val
                .get("entryCommand")
                .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
        });

    if let Some(entry) = resolved_entry.as_ref().filter(|e| !e.is_empty()) {
        let first = &entry[0];
        let candidate = plugin_dir.join(first);
        if has_cargo && first.contains("target/release/") && !candidate.is_file() {
            let _ = plugin_host::build_plugin(plugin_id)?;
        }
        if candidate.is_file() {
            let bin_name = candidate
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("{}.bin", sanitize_dir_name(plugin_id)));
            binary_to_pack = Some((candidate, bin_name));
        }
    }

    // Rewrite manifest for closed-source precompiled distribution
    if let Some(obj) = manifest_val.as_object_mut() {
        obj.insert("builtin".into(), serde_json::Value::Bool(false));
        obj.insert("openSource".into(), serde_json::Value::Bool(false));
        obj.insert(
            "distribution".into(),
            serde_json::Value::String(if binary_to_pack.is_some() {
                "precompiled".into()
            } else {
                "ui_only".into()
            }),
        );

        if let Some((_, ref bin_name)) = binary_to_pack {
            let mut new_cmd = vec![format!("bin/{bin_name}")];
            if let Some(entry) = resolved_entry.as_ref() {
                if entry.len() > 1 {
                    new_cmd.extend(entry[1..].iter().cloned());
                }
            }
            let mut cmd_map = serde_json::Map::new();
            cmd_map.insert(
                cur_os.to_string(),
                serde_json::Value::Array(
                    new_cmd
                        .into_iter()
                        .map(serde_json::Value::String)
                        .collect(),
                ),
            );
            obj.insert("entryCommands".into(), serde_json::Value::Object(cmd_map));
            obj.remove("entryCommand");
            obj.insert(
                "platforms".into(),
                serde_json::Value::Array(vec![serde_json::Value::String(cur_os.to_string())]),
            );
        }
    }

    let out_dir = packages_root_dir();
    fs::create_dir_all(&out_dir).map_err(|e| format!("创建打包输出目录失败: {e}"))?;

    let filename = if binary_to_pack.is_some() {
        format!(
            "{}-v{}-{}-{}.dtplugin",
            sanitize_dir_name(&plugin.id),
            plugin.version,
            cur_os,
            current_arch_name()
        )
    } else {
        format!(
            "{}-v{}-universal.dtplugin",
            sanitize_dir_name(&plugin.id),
            plugin.version
        )
    };
    let out_path = out_dir.join(&filename);

    let file = fs::File::create(&out_path)
        .map_err(|e| format!("创建输出插件包失败 ({}): {e}", out_path.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    // 1. Write rewritten plugin.json
    let manifest_bytes = serde_json::to_string_pretty(&manifest_val)
        .map_err(|e| format!("序列化打包清单失败: {e}"))?;
    zip.start_file("plugin.json", options)
        .map_err(|e| format!("写入 plugin.json 失败: {e}"))?;
    zip.write_all(manifest_bytes.as_bytes())
        .map_err(|e| format!("写入 plugin.json 数据失败: {e}"))?;

    // 2. Pack UI and optional static assets directories
    for sub in ["ui", "assets", "resources"] {
        let sub_path = plugin_dir.join(sub);
        if sub_path.is_dir() {
            add_dir_to_zip(&mut zip, &sub_path, sub, options)?;
        }
    }

    // 3. Pack precompiled binary under bin/<exe>
    if let Some((bin_path, bin_name)) = binary_to_pack {
        let bin_bytes = fs::read(&bin_path)
            .map_err(|e| format!("读取编译产物 {} 失败: {e}", bin_path.display()))?;
        let bin_opts = options.unix_permissions(0o755);
        zip.start_file(format!("bin/{bin_name}"), bin_opts)
            .map_err(|e| format!("写入二进制条目失败: {e}"))?;
        zip.write_all(&bin_bytes)
            .map_err(|e| format!("写入二进制数据失败: {e}"))?;
    } else if plugin_dir.join("bin").is_dir() {
        add_dir_to_zip(&mut zip, &plugin_dir.join("bin"), "bin", options)?;
    }

    zip.finish()
        .map_err(|e| format!("完成 .dtplugin 压缩包封装失败: {e}"))?;

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let sha256 = fs::read(&out_path).ok().map(|b| sha256_hex(&b));

    Ok(PluginPackageResult {
        output_path: out_path.to_string_lossy().into_owned(),
        size_bytes,
        plugin_id: plugin.id,
        version: plugin.version,
        sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_semver_and_prefix() {
        assert!(is_newer_version("1.2.0", "1.1.9"));
        assert!(is_newer_version("v2.0.0", "1.9.9"));
        assert!(!is_newer_version("1.2.0", "1.2.0"));
        assert!(!is_newer_version("1.1.0", "1.2.0"));
        assert!(is_newer_version("1.0.1", "1.0"));
    }

    #[test]
    fn safe_archive_path_rejects_parent_dir() {
        assert!(is_safe_archive_path(Path::new("plugin.json")));
        assert!(is_safe_archive_path(Path::new("bin/tool.exe")));
        assert!(!is_safe_archive_path(Path::new("../evil")));
        assert!(!is_safe_archive_path(Path::new("ui/../../evil")));
    }

    #[test]
    fn sha256_matches_fips_test_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(verify_sha256(
            b"abc",
            Some("sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD")
        )
        .is_ok());
        assert!(verify_sha256(b"abc", Some("0000")).is_err());
        assert!(verify_sha256(b"abc", None).is_ok());
    }

    #[test]
    fn default_official_sources_enable_only_gitee() {
        let sources = default_official_market_sources();
        assert_eq!(sources.len(), 2);
        let enabled: Vec<&MarketSource> = sources.iter().filter(|s| s.enabled).collect();
        assert_eq!(enabled.len(), 1);
        assert_eq!(enabled[0].id, "gitee-official");
        assert!(sources.iter().any(|s| s.id == "github-official" && !s.enabled));
    }

    #[test]
    fn resolve_install_dir_avoids_sanitized_name_collision() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("devtools-collision-test-{ts}"));
        let existing = root.join("com-foo-bar");
        fs::create_dir_all(&existing).unwrap();
        fs::write(existing.join("plugin.json"), r#"{"id":"com.foo.bar"}"#).unwrap();

        // Same plugin ID reuses the directory
        assert_eq!(resolve_install_dir(&root, "com.foo.bar", None), existing);
        // Different ID collapsing to same sanitized name gets a hash suffix
        let other = resolve_install_dir(&root, "com-foo-bar", None);
        assert_ne!(other, existing);
        assert!(other.file_name().unwrap().to_string_lossy().starts_with("com-foo-bar-"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn atomic_swap_dir_replaces_and_cleans_backup() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("devtools-swap-test-{ts}"));
        let target = root.join("demo");
        let staging = root.join(".staging-demo-1");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(&staging).unwrap();
        fs::write(target.join("ver.txt"), "1.0.0").unwrap();
        fs::write(staging.join("ver.txt"), "2.0.0").unwrap();

        atomic_swap_dir(&root, &staging, &target, "demo").unwrap();
        assert_eq!(fs::read_to_string(target.join("ver.txt")).unwrap(), "2.0.0");
        assert!(!staging.exists());
        let leftovers: Vec<_> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".backup-"))
            .collect();
        assert!(leftovers.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn atomic_write_file_writes_and_replaces_cleanly() {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("devtools-aw-test-{ts}"))
            .join("state.json");
        crate::atomic_write_file(&path, "{\"v\":1}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"v\":1}");
        crate::atomic_write_file(&path, "{\"v\":2}").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"v\":2}");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
