use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use devtools_core::{PluginActionDef, PluginInvokeResult, PluginRecord, PluginSettingField, PluginUiSpec};
use serde::{Deserialize, Serialize};

use crate::{app_data_dir, open_directory};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct PersistentWorker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

fn worker_pool() -> &'static Mutex<HashMap<String, PersistentWorker>> {
    static POOL: OnceLock<Mutex<HashMap<String, PersistentWorker>>> = OnceLock::new();
    POOL.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn stop_persistent_worker(plugin_id: &str) {
    if let Ok(mut pool) = worker_pool().lock() {
        if let Some(mut worker) = pool.remove(plugin_id) {
            let _ = worker.child.kill();
            let _ = worker.child.wait();
        }
    }
}

pub fn stop_all_persistent_workers() {
    if let Ok(mut pool) = worker_pool().lock() {
        for (_, mut worker) in pool.drain() {
            let _ = worker.child.kill();
            let _ = worker.child.wait();
        }
    }
}

/// Spawn persistent backend workers on app startup for all enabled plugins
/// declaring `autoStart: true` + `persistent: true` (and `background:daemon` or `*` permission).
pub fn start_autostart_plugins() -> Vec<String> {
    let mut started = Vec::new();
    for plugin in list_plugins() {
        if !plugin.enabled || !plugin.supported_on_current_os {
            continue;
        }
        if !plugin.auto_start || !plugin.persistent {
            continue;
        }
        let has_perm = plugin
            .permissions
            .iter()
            .any(|p| p == "background:daemon" || p == "*");
        if !has_perm {
            continue;
        }
        let Some(entry) = resolve_entry_command(&plugin) else {
            continue;
        };
        let Some(plugin_dir) = plugin.plugin_dir.as_deref() else {
            continue;
        };
        let Ok(mut pool) = worker_pool().lock() else {
            continue;
        };
        if pool.contains_key(&plugin.id) {
            continue;
        }
        let mut cmd = spawn_command_for_plugin(entry, plugin_dir);
        if let Ok(mut child) = cmd.spawn() {
            if let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) {
                pool.insert(
                    plugin.id.clone(),
                    PersistentWorker {
                        child,
                        stdin,
                        stdout: BufReader::new(stdout),
                        next_id: 1,
                    },
                );
                started.push(plugin.id);
            } else {
                let _ = child.kill();
            }
        }
    }
    started
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PluginStateStore {
    enabled_map: HashMap<String, bool>,
    #[serde(default)]
    uninstalled_ids: HashSet<String>,
    #[serde(default)]
    plugin_order: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiskPluginManifest {
    #[serde(default = "default_manifest_version")]
    manifest_version: u32,
    id: String,
    name: String,
    #[serde(default = "default_version")]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_author")]
    author: String,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default)]
    builtin: bool,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default = "default_order")]
    order: i32,
    #[serde(default)]
    nav_label: Option<String>,
    #[serde(default)]
    ui: Option<PluginUiSpec>,
    #[serde(default)]
    platforms: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    entry_command: Option<Vec<String>>,
    #[serde(default)]
    entry_commands: Option<HashMap<String, Vec<String>>>,
    #[serde(default)]
    persistent: bool,
    #[serde(default)]
    auto_start: bool,
    #[serde(default)]
    actions: Vec<PluginActionDef>,
    #[serde(default)]
    settings_schema: Vec<PluginSettingField>,
    #[serde(default)]
    open_source: Option<bool>,
    #[serde(default)]
    distribution: Option<String>,
    #[serde(default)]
    homepage: Option<String>,
    #[serde(default)]
    repo_url: Option<String>,
}

fn default_manifest_version() -> u32 {
    2
}
fn default_version() -> String {
    "1.0.0".into()
}
fn default_author() -> String {
    "Community".into()
}
fn default_kind() -> String {
    "rpc_tool".into()
}
fn default_category() -> String {
    "扩展工具".into()
}
fn default_order() -> i32 {
    100
}

pub fn current_os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn current_arch_name() -> &'static str {
    std::env::consts::ARCH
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

fn is_supported_on_current_os(platforms: &[String]) -> bool {
    if platforms.is_empty() {
        return true;
    }
    let cur = current_os_name();
    platforms.iter().any(|p| {
        let norm = normalize_platform(p);
        norm == "*" || norm == cur
    })
}

pub fn plugins_root_dir() -> PathBuf {
    app_data_dir().join("plugins")
}

pub fn docs_root_dir() -> PathBuf {
    app_data_dir().join("docs")
}

fn plugin_storage_dir() -> PathBuf {
    app_data_dir().join("plugin_storage")
}

fn plugin_settings_dir() -> PathBuf {
    app_data_dir().join("plugin_settings")
}

fn sanitize_plugin_id_for_file(plugin_id: &str) -> String {
    plugin_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn dir_contains_plugins(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| e.path().is_dir() && e.path().join("plugin.json").is_file())
}

pub fn bundled_plugins_dir() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let workspace_plugins = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("plugins");

    // In debug / `tauri dev`, prefer the live workspace `plugins/` folder first so stale
    // `target/debug/plugins` build snapshots never overwrite newly edited plugins.
    if cfg!(debug_assertions) {
        candidates.push(workspace_plugins.clone());
        if let Ok(cwd) = std::env::current_dir() {
            let mut cur = Some(cwd);
            for _ in 0..5 {
                if let Some(p) = cur {
                    candidates.push(p.join("plugins"));
                    cur = p.parent().map(Path::to_path_buf);
                } else {
                    break;
                }
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent().map(Path::to_path_buf);
        for _ in 0..7 {
            if let Some(p) = cur {
                candidates.push(p.join("plugins"));
                candidates.push(p.join("resources").join("plugins"));
                cur = p.parent().map(Path::to_path_buf);
            } else {
                break;
            }
        }
    }

    if !cfg!(debug_assertions) {
        if let Ok(cwd) = std::env::current_dir() {
            let mut cur = Some(cwd);
            for _ in 0..5 {
                if let Some(p) = cur {
                    candidates.push(p.join("plugins"));
                    cur = p.parent().map(Path::to_path_buf);
                } else {
                    break;
                }
            }
        }
        candidates.push(workspace_plugins);
    }

    candidates.into_iter().find(|p| dir_contains_plugins(p))
}

fn state_file() -> PathBuf {
    app_data_dir().join("plugins_state.json")
}

fn load_state() -> PluginStateStore {
    fs::read_to_string(state_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(store: &PluginStateStore) -> Result<(), String> {
    let path = state_file();
    let text = serde_json::to_string_pretty(store)
        .map_err(|e| format!("序列化插件状态失败: {e}"))?;
    crate::atomic_write_file(&path, &text)
}

fn scan_plugins_in_dir(
    root: &Path,
    default_builtin: bool,
    state: &PluginStateStore,
    map: &mut BTreeMap<String, PluginRecord>,
) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let cur_os = current_os_name().to_string();

    // Sort directory entries deterministically and skip internal staging/backup folders
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            if !p.is_dir() {
                return false;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            !name.starts_with(".staging-") && !name.starts_with(".backup-")
        })
        .collect();
    dirs.sort();

    for dir in dirs {
        let manifest_path = dir.join("plugin.json");
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<DiskPluginManifest>(&raw) else {
            continue;
        };

        if let Some(existing) = map.get(&manifest.id) {
            let keep_new = crate::plugin_market::is_newer_version(&manifest.version, &existing.version);
            eprintln!(
                "[devtools-plugin-host] 警告：检测到重复插件 ID `{}`（{} v{} vs {} v{}），保留 {}",
                manifest.id,
                existing.plugin_dir.as_deref().unwrap_or("?"),
                existing.version,
                dir.display(),
                manifest.version,
                if keep_new { dir.display().to_string() } else { existing.plugin_dir.clone().unwrap_or_default() }
            );
            if !keep_new {
                continue;
            }
        }

        let normalized_platforms: Vec<String> = if manifest.platforms.is_empty() {
            vec!["windows".into(), "macos".into(), "linux".into()]
        } else {
            manifest
                .platforms
                .iter()
                .map(|p| normalize_platform(p))
                .collect()
        };

        let supported = is_supported_on_current_os(&normalized_platforms);
        let enabled = supported && *state.enabled_map.get(&manifest.id).unwrap_or(&true);
        let inferred_dist = manifest.distribution.clone().unwrap_or_else(|| {
            if dir.join("Cargo.toml").is_file() {
                "source".into()
            } else if manifest.entry_command.is_some() || manifest.entry_commands.is_some() {
                "precompiled".into()
            } else {
                "ui_only".into()
            }
        });
        let inferred_open_source = manifest
            .open_source
            .unwrap_or_else(|| inferred_dist != "precompiled");

        let record = PluginRecord {
            manifest_version: manifest.manifest_version,
            id: manifest.id.clone(),
            name: manifest.name,
            version: manifest.version,
            description: manifest.description,
            author: manifest.author,
            kind: manifest.kind,
            category: manifest.category,
            builtin: if default_builtin { true } else { manifest.builtin },
            enabled,
            icon: manifest.icon,
            order: manifest.order,
            nav_label: manifest.nav_label,
            ui: manifest.ui,
            platforms: normalized_platforms,
            supported_on_current_os: supported,
            current_os: cur_os.clone(),
            tags: manifest.tags,
            permissions: manifest.permissions,
            entry_command: manifest.entry_command,
            entry_commands: manifest.entry_commands,
            persistent: manifest.persistent,
            auto_start: manifest.auto_start,
            actions: manifest.actions,
            settings_schema: manifest.settings_schema,
            plugin_dir: Some(dir.to_string_lossy().into_owned()),
            open_source: Some(inferred_open_source),
            distribution: Some(inferred_dist),
            homepage: manifest.homepage,
            repo_url: manifest.repo_url,
        };
        map.insert(manifest.id, record);
    }
}

fn copy_dir_sync(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name == "target" || name == "node_modules" || name == ".git" {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        if src_path.is_dir() {
            copy_dir_sync(&src_path, &dst_path);
        } else if src_path.is_file() {
            let should_copy = match (fs::metadata(&src_path), fs::metadata(&dst_path)) {
                (Ok(sm), Ok(dm)) => match (sm.modified(), dm.modified()) {
                    (Ok(s_mod), Ok(d_mod)) => s_mod > d_mod,
                    _ => false,
                },
                (Ok(_), Err(_)) => true,
                _ => false,
            };
            if should_copy {
                let _ = fs::copy(&src_path, &dst_path);
            }
        }
    }
}

/// Materialize all bundled official plugins into `<app_data_dir>/plugins/` so EVERY plugin
/// and all application data live under one unified App Data directory.
pub fn sync_bundled_plugins_to_app_data() {
    let user_root = plugins_root_dir();
    let _ = fs::create_dir_all(&user_root);
    let Some(bundled) = bundled_plugins_dir() else {
        return;
    };
    let Ok(entries) = fs::read_dir(&bundled) else {
        return;
    };
    let state = load_state();
    for entry in entries.flatten() {
        let src_dir = entry.path();
        let manifest_path = src_dir.join("plugin.json");
        if !src_dir.is_dir() || !manifest_path.is_file() {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&manifest_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(id) = val.get("id").and_then(|v| v.as_str()) {
                    if state.uninstalled_ids.contains(id) {
                        continue;
                    }
                }
            }
        }
        let dst_dir = user_root.join(entry.file_name());
        copy_dir_sync(&src_dir, &dst_dir);
    }
}

pub fn mark_plugin_installed(plugin_id: &str) -> Result<(), String> {
    let mut state = load_state();
    state.uninstalled_ids.remove(plugin_id);
    state.enabled_map.insert(plugin_id.to_string(), true);
    save_state(&state)
}

pub fn list_plugins() -> Vec<PluginRecord> {
    sync_bundled_plugins_to_app_data();
    let _ = sync_dev_guide_to_app_data();

    let state = load_state();
    let mut map: BTreeMap<String, PluginRecord> = BTreeMap::new();

    // Unified single source of truth: <app_data_dir>/plugins/
    let user_root = plugins_root_dir();
    scan_plugins_in_dir(&user_root, false, &state, &mut map);

    let mut list: Vec<PluginRecord> = map.into_values().collect();
    let order_index: HashMap<&str, usize> = state
        .plugin_order
        .iter()
        .enumerate()
        .map(|(idx, id)| (id.as_str(), idx))
        .collect();
    list.sort_by(|a, b| {
        let ai = order_index.get(a.id.as_str()).copied().unwrap_or(usize::MAX);
        let bi = order_index.get(b.id.as_str()).copied().unwrap_or(usize::MAX);
        ai.cmp(&bi)
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.id.cmp(&b.id))
    });
    list
}

pub fn reorder_plugins(ordered_ids: Vec<String>) -> Result<Vec<PluginRecord>, String> {
    let mut state = load_state();
    let mut seen: HashSet<String> = HashSet::new();
    let cleaned: Vec<String> = ordered_ids
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && seen.insert(s.clone()))
        .collect();
    state.plugin_order = cleaned;
    save_state(&state)?;
    Ok(list_plugins())
}

/// Real hot-reload: stop all persistent backend workers so modified binaries/scripts restart fresh,
/// sync any newer bundled plugins/docs, re-scan manifests from disk, and revive autoStart daemons.
pub fn reload_plugins() -> Vec<PluginRecord> {
    stop_all_persistent_workers();
    let list = list_plugins();
    let _ = start_autostart_plugins();
    list
}

pub fn set_plugin_enabled(plugin_id: &str, enabled: bool) -> Result<Vec<PluginRecord>, String> {
    // Always stop any existing persistent worker when toggling so re-enabling starts fresh.
    stop_persistent_worker(plugin_id);
    if enabled {
        if let Some(plugin) = list_plugins().into_iter().find(|p| p.id == plugin_id) {
            if !plugin.supported_on_current_os {
                return Err(format!(
                    "插件「{}」仅支持 [{}]，不支持当前系统 ({})",
                    plugin.name,
                    plugin.platforms.join(", "),
                    current_os_name()
                ));
            }
        }
    }
    let mut state = load_state();
    state.enabled_map.insert(plugin_id.to_string(), enabled);
    save_state(&state)?;
    Ok(list_plugins())
}

pub fn check_plugin_permission(plugin_id: &str, required_perm: &str) -> Result<PluginRecord, String> {
    let plugin = list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;

    if !plugin.supported_on_current_os {
        return Err(format!(
            "插件「{}」不支持当前操作系统 ({})",
            plugin.name,
            current_os_name()
        ));
    }

    if !plugin.enabled {
        return Err(format!("插件「{}」当前已禁用，无法调用宿主能力", plugin.name));
    }

    if !plugin.permissions.iter().any(|p| p == required_perm || p == "*") {
        return Err(format!(
            "权限拒绝：插件「{}」未在 plugin.json 中声明权限 `{}`",
            plugin.name, required_perm
        ));
    }

    Ok(plugin)
}

fn resolve_safe_subpath(base_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    let rel_path = Path::new(rel);
    if rel_path.is_absolute()
        || rel_path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(format!("非法的相对路径: {rel}"));
    }
    Ok(base_dir.join(rel_path))
}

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

fn image_mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

fn inline_img_tags_in_line(line: &str, ui_dir: &Path, plugin_root: &Path) -> String {
    if !line.contains("<img") || !line.contains("src=\"") {
        return line.to_string();
    }
    let mut result = line.to_string();
    let mut search_from = 0usize;
    while let Some(rel_pos) = result[search_from..].find("src=\"") {
        let val_start = search_from + rel_pos + 5;
        let Some(val_end_rel) = result[val_start..].find('"') else {
            break;
        };
        let val_end = val_start + val_end_rel;
        let src = result[val_start..val_end].to_string();
        if !src.contains("://") && !src.starts_with("data:") {
            let clean = src.trim_start_matches("./");
            if let Ok(path) = resolve_safe_subpath(ui_dir, clean)
                .or_else(|_| resolve_safe_subpath(plugin_root, clean))
            {
                if let Some(mime) = image_mime_for_path(&path) {
                    if let Ok(bytes) = fs::read(&path) {
                        let data_uri = format!("data:{mime};base64,{}", base64_encode(&bytes));
                        result.replace_range(val_start..val_end, &data_uri);
                        search_from = val_start + data_uri.len() + 1;
                        continue;
                    }
                }
            }
        }
        search_from = val_end + 1;
    }
    result
}

fn inline_local_ui_assets(html: String, ui_dir: &Path, plugin_root: &Path) -> String {
    let mut out = String::with_capacity(html.len());
    for line in html.lines() {
        let trimmed = line.trim();
        let mut replaced = None;

        if trimmed.starts_with("<link")
            && trimmed.contains("stylesheet")
            && trimmed.contains("href=\"")
        {
            if let Some(href) = extract_attr(trimmed, "href=\"") {
                if !href.contains("://") && !href.starts_with("data:") {
                    let clean = href.trim_start_matches("./");
                    if let Ok(path) = resolve_safe_subpath(ui_dir, clean)
                        .or_else(|_| resolve_safe_subpath(plugin_root, clean))
                    {
                        if let Ok(css) = fs::read_to_string(&path) {
                            replaced = Some(format!("<style>\n{css}\n</style>"));
                        }
                    }
                }
            }
        }

        if replaced.is_none()
            && trimmed.starts_with("<script")
            && trimmed.contains("src=\"")
            && trimmed.ends_with("</script>")
        {
            if let Some(src) = extract_attr(trimmed, "src=\"") {
                if !src.contains("://") && !src.starts_with("data:") {
                    let clean = src.trim_start_matches("./");
                    if let Ok(path) = resolve_safe_subpath(ui_dir, clean)
                        .or_else(|_| resolve_safe_subpath(plugin_root, clean))
                    {
                        if let Ok(js) = fs::read_to_string(&path) {
                            replaced = Some(format!("<script>\n{js}\n</script>"));
                        }
                    }
                }
            }
        }

        if let Some(rep) = replaced {
            out.push_str(&rep);
        } else {
            out.push_str(&inline_img_tags_in_line(line, ui_dir, plugin_root));
        }
        out.push('\n');
    }
    out
}

fn extract_attr<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let start = tag.find(key)? + key.len();
    let rest = &tag[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

pub fn read_plugin_ui_html(plugin_id: &str) -> Result<String, String> {
    let plugin = list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;

    if !plugin.supported_on_current_os {
        return Err(format!(
            "插件「{}」仅支持 [{}]，不支持当前系统 ({})",
            plugin.name,
            plugin.platforms.join(", "),
            current_os_name()
        ));
    }

    if !plugin.enabled {
        return Err(format!("插件「{}」当前已禁用", plugin.name));
    }

    let ui = plugin
        .ui
        .as_ref()
        .ok_or_else(|| format!("插件「{}」未声明独立 UI 入口 (ui.entry)", plugin.name))?;

    let plugin_dir = Path::new(
        plugin
            .plugin_dir
            .as_deref()
            .ok_or_else(|| format!("插件「{}」缺少本地插件目录", plugin.name))?,
    );

    let full_path = resolve_safe_subpath(plugin_dir, &ui.entry)?;
    let raw_html = fs::read_to_string(&full_path)
        .map_err(|e| format!("读取插件界面文件失败（{}）：{e}", full_path.display()))?;

    let ui_dir = full_path.parent().unwrap_or(plugin_dir);
    Ok(inline_local_ui_assets(raw_html, ui_dir, plugin_dir))
}

// ---- Plugin-scoped KV Storage ----

fn load_plugin_kv(plugin_id: &str) -> HashMap<String, serde_json::Value> {
    let path = plugin_storage_dir().join(format!("{}.json", sanitize_plugin_id_for_file(plugin_id)));
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_plugin_kv(
    plugin_id: &str,
    map: &HashMap<String, serde_json::Value>,
) -> Result<(), String> {
    let path = plugin_storage_dir().join(format!("{}.json", sanitize_plugin_id_for_file(plugin_id)));
    let text = serde_json::to_string_pretty(map)
        .map_err(|e| format!("序列化插件存储失败: {e}"))?;
    crate::atomic_write_file(&path, &text)
}

pub fn storage_get(plugin_id: &str, key: &str) -> serde_json::Value {
    load_plugin_kv(plugin_id)
        .get(key)
        .cloned()
        .unwrap_or(serde_json::Value::Null)
}

pub fn storage_set(
    plugin_id: &str,
    key: &str,
    value: serde_json::Value,
) -> Result<(), String> {
    let mut map = load_plugin_kv(plugin_id);
    map.insert(key.to_string(), value);
    save_plugin_kv(plugin_id, &map)
}

pub fn storage_delete(plugin_id: &str, key: &str) -> Result<(), String> {
    let mut map = load_plugin_kv(plugin_id);
    map.remove(key);
    save_plugin_kv(plugin_id, &map)
}

pub fn storage_list(plugin_id: &str) -> Vec<String> {
    let mut keys: Vec<String> = load_plugin_kv(plugin_id).into_keys().collect();
    keys.sort();
    keys
}

pub fn exec_plugin_command(
    plugin: &PluginRecord,
    program: &str,
    args: &[String],
    cwd: Option<&str>,
) -> Result<serde_json::Value, String> {
    let start = Instant::now();
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(dir) = cwd.or(plugin.plugin_dir.as_deref()) {
        cmd.current_dir(dir);
    }

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("执行命令 `{program}` 失败: {e}"))?;

    Ok(serde_json::json!({
        "ok": output.status.success(),
        "exitCode": output.status.code().unwrap_or(-1),
        "stdout": String::from_utf8_lossy(&output.stdout).to_string(),
        "stderr": String::from_utf8_lossy(&output.stderr).to_string(),
        "durationMs": start.elapsed().as_millis() as u64,
    }))
}

/// Execute a command with OS administrator elevation (Windows UAC / macOS osascript / Linux pkexec).
pub fn exec_plugin_command_elevated(
    plugin: &PluginRecord,
    program: &str,
    args: &[String],
    cwd: Option<&str>,
) -> Result<serde_json::Value, String> {
    let start = Instant::now();
    let work_dir = cwd.or(plugin.plugin_dir.as_deref()).unwrap_or(".");

    #[cfg(target_os = "windows")]
    let output = {
        let esc_ps = |s: &str| s.replace('\'', "''");
        let joined_args = args
            .iter()
            .map(|a| format!("'{}'", esc_ps(a)))
            .collect::<Vec<_>>()
            .join(",");
        let script = if args.is_empty() {
            format!(
                "$p = Start-Process -FilePath '{}' -WorkingDirectory '{}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
                esc_ps(program),
                esc_ps(work_dir)
            )
        } else {
            format!(
                "$p = Start-Process -FilePath '{}' -ArgumentList @({}) -WorkingDirectory '{}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
                esc_ps(program),
                joined_args,
                esc_ps(work_dir)
            )
        };
        Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("拉起 UAC 提权执行 `{program}` 失败: {e}"))?
    };

    #[cfg(target_os = "macos")]
    let output = {
        let full = std::iter::once(program)
            .chain(args.iter().map(String::as_str))
            .map(|s| format!("'{}'", s.replace('\'', "'\\''")))
            .collect::<Vec<_>>()
            .join(" ");
        let script = format!(
            "do shell script \"cd '{}' && {}\" with administrator privileges",
            work_dir.replace('\'', "'\\''"),
            full.replace('"', "\\\"")
        );
        Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| format!("拉起 macOS 提权执行 `{program}` 失败: {e}"))?
    };

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let output = {
        let mut cmd = Command::new("pkexec");
        cmd.arg(program).args(args).current_dir(work_dir);
        cmd.output()
            .map_err(|e| format!("拉起 pkexec 提权执行 `{program}` 失败: {e}"))?
    };

    Ok(serde_json::json!({
        "ok": output.status.success(),
        "exitCode": output.status.code().unwrap_or(-1),
        "stdout": String::from_utf8_lossy(&output.stdout).to_string(),
        "stderr": String::from_utf8_lossy(&output.stderr).to_string(),
        "durationMs": start.elapsed().as_millis() as u64,
        "elevated": true,
    }))
}

/// Compile a Rust native plugin in-place via `cargo build --release`.
pub fn build_plugin(plugin_id: &str) -> Result<String, String> {
    let plugins = list_plugins();
    let plugin = plugins
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;

    let plugin_dir = plugin
        .plugin_dir
        .as_deref()
        .ok_or_else(|| "插件缺少本地目录".to_string())?;

    let cargo_toml = Path::new(plugin_dir).join("Cargo.toml");
    if !cargo_toml.is_file() {
        return Err(format!("插件「{}」目录下未找到 Cargo.toml，无需编译", plugin.name));
    }

    // Stop any running persistent worker so Windows won't lock the .exe binary
    stop_persistent_worker(plugin_id);

    let start = Instant::now();
    let mut cmd = Command::new("cargo");
    cmd.args(["build", "--release"])
        .current_dir(plugin_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("启动 cargo 编译失败：{e}。请确认本机已安装 Rust 工具链 (cargo)。"))?;

    let duration_ms = start.elapsed().as_millis();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Rust 插件编译失败：\n{stderr}"));
    }

    Ok(format!(
        "Rust 原生插件「{}」Release 编译成功（耗时 {} ms），现在可直接高速运行！",
        plugin.name, duration_ms
    ))
}

pub fn uninstall_plugin(plugin_id: &str) -> Result<Vec<PluginRecord>, String> {
    let plugins = list_plugins();
    let target = plugins
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;
    stop_persistent_worker(plugin_id);
    if let Some(dir) = target.plugin_dir {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除插件目录失败: {e}"))?;
    }
    let mut state = load_state();
    state.enabled_map.remove(plugin_id);
    if target.builtin {
        state.uninstalled_ids.insert(plugin_id.to_string());
    }
    let _ = save_state(&state);
    Ok(list_plugins())
}

pub fn open_plugins_dir() -> Result<(), String> {
    let root = plugins_root_dir();
    fs::create_dir_all(&root).map_err(|e| format!("创建插件目录失败: {e}"))?;
    open_directory(&root.to_string_lossy())
}

pub fn open_builtin_plugins_dir() -> Result<(), String> {
    sync_bundled_plugins_to_app_data();
    open_plugins_dir()
}

pub fn open_docs_dir() -> Result<(), String> {
    let _ = sync_dev_guide_to_app_data();
    let dir = docs_root_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建文档目录失败: {e}"))?;
    open_directory(&dir.to_string_lossy())
}

pub fn open_plugin_dir(plugin_id: &str) -> Result<(), String> {
    let plugins = list_plugins();
    let target = plugins
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;
    let dir = target
        .plugin_dir
        .ok_or_else(|| format!("插件「{}」没有关联本地目录", target.name))?;
    open_directory(&dir)
}

fn find_bundled_doc(filename: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let workspace_doc = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docs")
        .join(filename);
    if cfg!(debug_assertions) {
        candidates.push(workspace_doc.clone());
    }
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent().map(Path::to_path_buf);
        for _ in 0..7 {
            if let Some(p) = cur {
                candidates.push(p.join("docs").join(filename));
                candidates.push(p.join("resources").join("docs").join(filename));
                cur = p.parent().map(Path::to_path_buf);
            } else {
                break;
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let mut cur = Some(cwd);
        for _ in 0..5 {
            if let Some(p) = cur {
                candidates.push(p.join("docs").join(filename));
                cur = p.parent().map(Path::to_path_buf);
            } else {
                break;
            }
        }
    }
    if !cfg!(debug_assertions) {
        candidates.push(workspace_doc);
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub fn sync_doc_to_app_data(filename: &str) -> Result<PathBuf, String> {
    let dir = docs_root_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("创建文档目录失败: {e}"))?;
    let dst = dir.join(filename);
    if let Some(src) = find_bundled_doc(filename) {
        let should_copy = match (fs::metadata(&src), fs::metadata(&dst)) {
            (Ok(sm), Ok(dm)) => match (sm.modified(), dm.modified()) {
                (Ok(s_mod), Ok(d_mod)) => s_mod > d_mod,
                _ => false,
            },
            (Ok(_), Err(_)) => true,
            _ => false,
        };
        if should_copy {
            let _ = fs::copy(&src, &dst);
        }
    }
    Ok(dst)
}

pub fn sync_dev_guide_to_app_data() -> Result<PathBuf, String> {
    let _ = sync_doc_to_app_data("PLUGIN_MARKET_SPEC.md");
    sync_doc_to_app_data("PLUGIN_DEVELOPMENT_GUIDE.md")
}

pub fn read_plugin_dev_guide() -> Result<serde_json::Value, String> {
    let path = sync_dev_guide_to_app_data()?;
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("读取应用数据目录中的开发文档失败 ({}): {e}", path.display()))?;
    Ok(serde_json::json!({
        "path": path.to_string_lossy().to_string(),
        "content": content,
    }))
}

pub fn read_plugin_market_spec() -> Result<serde_json::Value, String> {
    let path = sync_doc_to_app_data("PLUGIN_MARKET_SPEC.md")?;
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("读取应用数据目录中的插件市场规范文档失败 ({}): {e}", path.display()))?;
    Ok(serde_json::json!({
        "path": path.to_string_lossy().to_string(),
        "content": content,
    }))
}

fn settings_file_for_plugin(plugin_id: &str) -> PathBuf {
    plugin_settings_dir().join(format!("{}.json", sanitize_plugin_id_for_file(plugin_id)))
}

pub fn get_plugin_settings(plugin_id: &str) -> serde_json::Value {
    let mut merged = serde_json::Map::new();
    if let Some(plugin) = list_plugins().into_iter().find(|p| p.id == plugin_id) {
        for field in plugin.settings_schema {
            if !field.default.is_null() {
                merged.insert(field.key, field.default);
            }
        }
    }
    let path = settings_file_for_plugin(plugin_id);
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(serde_json::Value::Object(saved)) = serde_json::from_str::<serde_json::Value>(&raw) {
            for (k, v) in saved {
                merged.insert(k, v);
            }
        }
    }
    serde_json::Value::Object(merged)
}

pub fn save_plugin_settings(plugin_id: &str, values: serde_json::Value) -> Result<serde_json::Value, String> {
    let obj = values
        .as_object()
        .ok_or_else(|| "插件配置必须为 JSON 对象".to_string())?;
    let path = settings_file_for_plugin(plugin_id);
    let text = serde_json::to_string_pretty(obj)
        .map_err(|e| format!("序列化插件配置失败: {e}"))?;
    crate::atomic_write_file(&path, &text)?;
    Ok(get_plugin_settings(plugin_id))
}

pub fn reset_plugin_settings(plugin_id: &str) -> Result<serde_json::Value, String> {
    let path = settings_file_for_plugin(plugin_id);
    if path.is_file() {
        let _ = fs::remove_file(&path);
    }
    Ok(get_plugin_settings(plugin_id))
}

fn resolve_entry_command<'a>(plugin: &'a PluginRecord) -> Option<&'a [String]> {
    if let Some(map) = plugin.entry_commands.as_ref() {
        let cur = current_os_name();
        if let Some(cmd) = map.get(cur).filter(|v| !v.is_empty()) {
            return Some(cmd.as_slice());
        }
        if let Some(cmd) = map.get("*").filter(|v| !v.is_empty()) {
            return Some(cmd.as_slice());
        }
    }
    plugin
        .entry_command
        .as_deref()
        .filter(|v| !v.is_empty())
}

fn spawn_command_for_plugin(entry: &[String], plugin_dir: &str) -> Command {
    let exe_candidate = Path::new(plugin_dir).join(&entry[0]);
    let program = if exe_candidate.is_file() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = fs::metadata(&exe_candidate) {
                let mode = meta.permissions().mode();
                if mode & 0o111 == 0 {
                    let _ = fs::set_permissions(&exe_candidate, fs::Permissions::from_mode(mode | 0o755));
                }
            }
        }
        exe_candidate.to_string_lossy().into_owned()
    } else {
        entry[0].clone()
    };

    let mut cmd = Command::new(program);
    if entry.len() > 1 {
        cmd.args(&entry[1..]);
    }
    cmd.current_dir(plugin_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

fn parse_rpc_line(
    stdout_str: &str,
    stderr_str: &str,
    success: bool,
    duration_ms: u64,
) -> PluginInvokeResult {
    let stderr = if stderr_str.is_empty() {
        None
    } else {
        Some(stderr_str.to_string())
    };

    if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(stdout_str) {
        if let Some(err_obj) = json_val.get("error") {
            let msg = err_obj
                .get("message")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| err_obj.to_string());
            return PluginInvokeResult {
                ok: false,
                output: msg,
                duration_ms,
                stderr,
            };
        }
        if let Some(result_val) = json_val.get("result") {
            let rendered = match result_val {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Object(map) if map.contains_key("output") => map
                    .get("output")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| serde_json::to_string_pretty(result_val).unwrap_or_default()),
                other => serde_json::to_string_pretty(other).unwrap_or_else(|_| other.to_string()),
            };
            return PluginInvokeResult {
                ok: success,
                output: rendered,
                duration_ms,
                stderr,
            };
        }
    }

    PluginInvokeResult {
        ok: success,
        output: if stdout_str.is_empty() {
            stderr_str.to_string()
        } else {
            stdout_str.to_string()
        },
        duration_ms,
        stderr,
    }
}

fn invoke_persistent(
    plugin_id: &str,
    entry: &[String],
    plugin_dir: &str,
    action: &str,
    input: &str,
) -> Result<PluginInvokeResult, String> {
    let mut pool = worker_pool()
        .lock()
        .map_err(|_| "插件进程池锁异常".to_string())?;

    let start = Instant::now();

    for attempt in 0..2 {
        let need_spawn = match pool.get_mut(plugin_id) {
            Some(worker) => !matches!(worker.child.try_wait(), Ok(None)),
            None => true,
        };

        if need_spawn {
            if let Some(mut dead) = pool.remove(plugin_id) {
                let _ = dead.child.kill();
                let _ = dead.child.wait();
            }
            let mut cmd = spawn_command_for_plugin(entry, plugin_dir);
            let mut child = cmd.spawn().map_err(|e| {
                if Path::new(plugin_dir).join("Cargo.toml").is_file() {
                    format!(
                        "尚未找到编译后的 Rust 二进制（{}）：{e}。请先点击「编译 Release」按钮！",
                        entry.join(" ")
                    )
                } else {
                    format!("启动常驻插件进程失败（命令: {}）：{e}", entry.join(" "))
                }
            })?;
            let stdin = child
                .stdin
                .take()
                .ok_or_else(|| "无法接管常驻插件 stdin".to_string())?;
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| "无法接管常驻插件 stdout".to_string())?;
            pool.insert(
                plugin_id.to_string(),
                PersistentWorker {
                    child,
                    stdin,
                    stdout: BufReader::new(stdout),
                    next_id: 1,
                },
            );
        }

        let worker = pool
            .get_mut(plugin_id)
            .ok_or_else(|| "无法获取常驻插件句柄".to_string())?;
        let req_id = worker.next_id;
        worker.next_id += 1;

        let plugin_settings = get_plugin_settings(plugin_id);
        let rpc_req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "method": action,
            "params": {
                "input": input,
                "settings": plugin_settings
            }
        });

        let write_ok = writeln!(worker.stdin, "{rpc_req}")
            .and_then(|_| worker.stdin.flush())
            .is_ok();

        if !write_ok {
            if let Some(mut broken) = pool.remove(plugin_id) {
                let _ = broken.child.kill();
                let _ = broken.child.wait();
            }
            if attempt == 0 {
                continue;
            }
            return Err("向常驻插件写入请求失败".into());
        }

        let mut resp_line = String::new();
        match worker.stdout.read_line(&mut resp_line) {
            Ok(0) => {
                if let Some(mut broken) = pool.remove(plugin_id) {
                    let _ = broken.child.kill();
                    let _ = broken.child.wait();
                }
                if attempt == 0 {
                    continue;
                }
                return Err("常驻插件进程意外退出（未返回 JSON-RPC 响应）".into());
            }
            Ok(_) => {
                let duration_ms = start.elapsed().as_millis() as u64;
                return Ok(parse_rpc_line(resp_line.trim(), "", true, duration_ms));
            }
            Err(e) => {
                if let Some(mut broken) = pool.remove(plugin_id) {
                    let _ = broken.child.kill();
                    let _ = broken.child.wait();
                }
                if attempt == 0 {
                    continue;
                }
                return Err(format!("读取常驻插件响应失败: {e}"));
            }
        }
    }

    Err("常驻插件调用重试失败".into())
}

fn newest_mtime_in_dir(dir: &Path) -> Option<std::time::SystemTime> {
    let entries = fs::read_dir(dir).ok()?;
    let mut latest: Option<std::time::SystemTime> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        let candidate = if path.is_dir() {
            newest_mtime_in_dir(&path)
        } else {
            fs::metadata(&path).and_then(|m| m.modified()).ok()
        };
        if let Some(t) = candidate {
            if latest.map(|cur| t > cur).unwrap_or(true) {
                latest = Some(t);
            }
        }
    }
    latest
}

/// Invoke a JSON-RPC 2.0 plugin action over stdin/stdout (supports persistent daemon pool & per-OS `entryCommands`).
pub fn invoke_plugin_action(
    plugin_id: &str,
    action: &str,
    input: &str,
) -> Result<PluginInvokeResult, String> {
    let plugins = list_plugins();
    let plugin = plugins
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;

    if !plugin.supported_on_current_os {
        return Err(format!(
            "插件「{}」仅支持 [{}]，不支持当前系统 ({})",
            plugin.name,
            plugin.platforms.join(", "),
            current_os_name()
        ));
    }

    if !plugin.enabled {
        return Err(format!("插件「{}」当前未启用，请先在插件中心开启", plugin.name));
    }

    let entry = resolve_entry_command(&plugin)
        .ok_or_else(|| format!("插件「{}」未为当前系统配置可执行入口 entryCommand/entryCommands", plugin.name))?;

    let plugin_dir = plugin
        .plugin_dir
        .as_deref()
        .ok_or_else(|| "插件缺少工作目录".to_string())?;

    // Auto-compile Rust native plugin if its release binary is missing or older than Cargo.toml / Cargo.lock / any file in src/
    if let Some(first) = entry.first() {
        let dir_path = Path::new(plugin_dir);
        let bin_path = dir_path.join(first);
        let cargo_toml = dir_path.join("Cargo.toml");
        if first.contains("target/release/") && cargo_toml.is_file() {
            let needs_build = if !bin_path.is_file() {
                true
            } else if let Ok(bin_mtime) = fs::metadata(&bin_path).and_then(|m| m.modified()) {
                let cargo_newer = fs::metadata(&cargo_toml)
                    .and_then(|m| m.modified())
                    .map(|t| t > bin_mtime)
                    .unwrap_or(false);
                let lock_newer = fs::metadata(dir_path.join("Cargo.lock"))
                    .and_then(|m| m.modified())
                    .map(|t| t > bin_mtime)
                    .unwrap_or(false);
                let src_newer = newest_mtime_in_dir(&dir_path.join("src"))
                    .map(|t| t > bin_mtime)
                    .unwrap_or(false);
                cargo_newer || lock_newer || src_newer
            } else {
                false
            };

            if needs_build {
                stop_persistent_worker(plugin_id);
                let _ = build_plugin(plugin_id)?;
            }
        }
    }

    if plugin.persistent {
        return invoke_persistent(plugin_id, entry, plugin_dir, action, input);
    }

    let start = Instant::now();
    let mut cmd = spawn_command_for_plugin(entry, plugin_dir);
    let mut child = cmd.spawn().map_err(|e| {
        if Path::new(plugin_dir).join("Cargo.toml").is_file() {
            format!(
                "尚未找到编译后的 Rust 二进制（{}）：{e}。请先点击「编译 Release」按钮！",
                entry.join(" ")
            )
        } else {
            format!(
                "启动插件进程失败（命令: {}）：{e}。请确认本机已安装对应运行时。",
                entry.join(" ")
            )
        }
    })?;

    let plugin_settings = get_plugin_settings(plugin_id);
    let rpc_req = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": action,
        "params": {
            "input": input,
            "settings": plugin_settings
        }
    });

    if let Some(mut stdin) = child.stdin.take() {
        let line = format!("{rpc_req}\n");
        let _ = stdin.write_all(line.as_bytes());
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("等待插件返回失败: {e}"))?;

    let duration_ms = start.elapsed().as_millis() as u64;
    let stdout_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr_str = String::from_utf8_lossy(&output.stderr).trim().to_string();

    Ok(parse_rpc_line(
        &stdout_str,
        &stderr_str,
        output.status.success(),
        duration_ms,
    ))
}

/// Generate a working external plugin scaffold inside `%LOCALAPPDATA%\DevTools\plugins\`.
/// Supports: "rust-native" | "hybrid-ui" | "python-toolbox" | "node-toolbox"
pub fn create_sample_plugin(template: &str) -> Result<Vec<PluginRecord>, String> {
    let root = plugins_root_dir();
    fs::create_dir_all(&root).map_err(|e| format!("创建插件目录失败: {e}"))?;

    match template {
        "rust-native" => {
            let dir = root.join("ext-rust-native");
            let src_dir = dir.join("src");
            fs::create_dir_all(&src_dir).map_err(|e| format!("创建 Rust 插件目录失败: {e}"))?;

            let manifest = serde_json::json!({
                "manifestVersion": 2,
                "id": "ext.rust-native",
                "name": "高性能原生引擎 (Rust 常驻插件)",
                "version": "1.0.0",
                "description": "零外部依赖的原生 Rust 常驻长连接 JSON-RPC 2.0 插件：一次启动常驻内存管道，后续调用亚毫秒级响应，支持十万次哈希压测与文本处理。",
                "author": "DevTools Rust SDK",
                "kind": "rpc_tool",
                "category": "原生性能",
                "icon": "terminal",
                "order": 120,
                "persistent": true,
                "platforms": ["windows", "macos", "linux"],
                "permissions": ["rpc:stdio", "text:transform"],
                "entryCommands": {
                    "windows": ["target/release/ext-rust-native.exe"],
                    "macos": ["target/release/ext-rust-native"],
                    "linux": ["target/release/ext-rust-native"]
                },
                "actions": [
                    { "id": "ping_daemon", "name": "常驻进程探活", "description": "返回常驻进程 PID 与累计调用次数，验证进程复用与 0ms 零冷启动", "inputPlaceholder": "留空或输入任意问候语" },
                    { "id": "bench_fnv64", "name": "10万次 FNV-1a 64位压测", "description": "在原生 Rust Release 下执行 100,000 次 64-bit 哈希计算并返回微秒级耗时", "inputPlaceholder": "输入待哈希的原始文本（默认 devtools-rust）" },
                    { "id": "text_stats", "name": "超快文本统计", "description": "统计输入文本的字节数、字符数、行数、词数与 FNV-1a 校验码", "inputPlaceholder": "粘贴任意多行文本或日志" }
                ],
                "settingsSchema": [
                    { "key": "defaultText", "label": "默认压测文本", "type": "string", "default": "devtools-rust", "description": "当输入为空时用于 FNV-1a 哈希压测的默认字符串" },
                    { "key": "benchIterations", "label": "压测循环次数", "type": "number", "default": 100000, "min": 1000, "max": 5000000, "description": "每次 bench_fnv64 执行的哈希迭代次数" },
                    { "key": "enableVerboseLog", "label": "输出详细调试信息", "type": "boolean", "default": false, "description": "在 stderr 输出调用追踪日志" }
                ]
            });

            let cargo_toml = r#"[package]
name = "ext-rust-native"
version = "1.0.0"
edition = "2021"

[profile.release]
opt-level = 3
lto = true
strip = true
"#;

            let main_rs = r#"use std::io::{self, BufRead, BufWriter, Write};
use std::time::Instant;

fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in data {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn extract_json_str(raw: &str, key: &str) -> String {
    let needle = format!("\"{}\"", key);
    let Some(pos) = raw.find(&needle) else { return String::new(); };
    let rest = &raw[pos + needle.len()..];
    let Some(colon) = rest.find(':') else { return String::new(); };
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return String::new();
    }
    let mut out = String::new();
    let mut chars = after_colon[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(esc) = chars.next() {
                    match esc {
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        other => out.push(other),
                    }
                }
            }
            '"' => break,
            other => out.push(other),
        }
    }
    out
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let pid = std::process::id();
    let mut call_count: u64 = 0;

    for line in stdin.lock().lines() {
        let Ok(raw) = line else { break };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        call_count += 1;

        let method = extract_json_str(trimmed, "method");
        let input = extract_json_str(trimmed, "input");

        let response_text = match method.as_str() {
            "ping_daemon" => {
                let echo = if input.is_empty() { "pong" } else { input.as_str() };
                format!(
                    "Rust 原生常驻进程响应成功！\n- 进程 PID: {pid}（多次调用保持不变，零冷启动）\n- 累计复用调用次数: #{call_count}\n- 架构: {}/{}\n- 回显: {echo}",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                )
            }
            "bench_fnv64" => {
                let sample = if input.is_empty() { "devtools-rust-native-plugin" } else { input.as_str() };
                let bytes = sample.as_bytes();
                let t0 = Instant::now();
                let mut acc: u64 = 0;
                for i in 0..100_000u64 {
                    acc ^= fnv1a_64(bytes).wrapping_add(i);
                }
                let elapsed = t0.elapsed();
                format!(
                    "原生 Rust Release 压测完成：\n- 迭代次数: 100,000 次 FNV-1a 64-bit\n- 总耗时: {:.3} ms ({} µs)\n- 结果校验值: 0x{:016x}\n- 常驻进程 PID: {pid}（调用 #{call_count}）",
                    elapsed.as_secs_f64() * 1000.0,
                    elapsed.as_micros(),
                    acc
                )
            }
            "text_stats" => {
                let bytes = input.len();
                let chars = input.chars().count();
                let lines = if input.is_empty() { 0 } else { input.lines().count() };
                let words = input.split_whitespace().count();
                let checksum = fnv1a_64(input.as_bytes());
                format!(
                    "文本统计结果（Rust 常驻 PID {pid}）：\n- 字节数 (UTF-8): {bytes}\n- 字符数: {chars}\n- 行数: {lines}\n- 词数: {words}\n- FNV-1a 64-bit: 0x{checksum:016x}"
                )
            }
            other => {
                let err = format!(
                    "{{\"jsonrpc\":\"2.0\",\"id\":{call_count},\"error\":{{\"code\":-32601,\"message\":\"未知方法: {}\"}}}}",
                    json_escape(other)
                );
                let _ = writeln!(out, "{err}");
                let _ = out.flush();
                continue;
            }
        };

        let resp = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":{call_count},\"result\":\"{}\"}}",
            json_escape(&response_text)
        );
        let _ = writeln!(out, "{resp}");
        let _ = out.flush();
    }
}
"#;

            fs::write(
                dir.join("plugin.json"),
                serde_json::to_string_pretty(&manifest).unwrap_or_default(),
            )
            .map_err(|e| format!("写入 plugin.json 失败: {e}"))?;
            fs::write(dir.join("Cargo.toml"), cargo_toml)
                .map_err(|e| format!("写入 Cargo.toml 失败: {e}"))?;
            fs::write(src_dir.join("main.rs"), main_rs)
                .map_err(|e| format!("写入 src/main.rs 失败: {e}"))?;
        }
        "hybrid-ui" => {
            let dir = root.join("ext-hybrid-notes");
            let ui_dir = dir.join("ui");
            fs::create_dir_all(&ui_dir).map_err(|e| format!("创建混合插件目录失败: {e}"))?;

            let manifest = serde_json::json!({
                "manifestVersion": 2,
                "id": "ext.hybrid-notes",
                "name": "开发者便签与系统信息 (混合 UI 插件)",
                "version": "1.0.0",
                "description": "演示高度自由的混合型 UI 插件：自带独立前端界面、持久化本地存储（storage:*）与跨平台系统信息检测。",
                "author": "DevTools SDK",
                "kind": "hybrid",
                "category": "效率工具",
                "icon": "wrench",
                "navLabel": "开发便签",
                "order": 150,
                "platforms": ["windows", "macos", "linux"],
                "ui": {
                    "entry": "ui/index.html",
                    "mode": "sandbox_iframe"
                },
                "permissions": ["storage:local", "system:info"]
            });

            let html = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8" />
  <title>开发者便签</title>
  <style>
    .wrap { display:flex; flex-direction:column; height:100vh; padding:20px 24px; gap:14px; }
    .top { display:flex; justify-content:space-between; align-items:center; gap:12px; }
    .title { font-size:17px; font-weight:700; margin:0; }
    .sub { font-size:12px; color:var(--dt-muted); margin-top:2px; }
    .badge { padding:4px 10px; border-radius:999px; background:var(--dt-primary-soft); color:var(--dt-primary); font-size:11.5px; font-weight:600; font-family:ui-monospace,Consolas,monospace; }
    textarea { flex:1; width:100%; padding:14px; border-radius:12px; border:1px solid var(--dt-border); background:var(--dt-surface-soft); font-size:13.5px; line-height:1.65; color:var(--dt-text); outline:none; resize:none; }
    textarea:focus { border-color:var(--dt-primary); background:#fff; }
    .bar { display:flex; justify-content:space-between; align-items:center; font-size:12px; color:var(--dt-muted); }
    .btn { height:32px; padding:0 14px; border-radius:8px; border:none; background:var(--dt-primary); color:#fff; font-weight:600; cursor:pointer; }
  </style>
</head>
<body>
  <div class="wrap">
    <div class="top">
      <div>
        <h1 class="title">开发者便签（独立 UI 插件示例）</h1>
        <div class="sub">使用 DevToolsHost.storage 持久化保存在本机独立存储中，可自由修改 ui/index.html 并热重载</div>
      </div>
      <span id="sysBadge" class="badge">检测系统...</span>
    </div>
    <textarea id="editor" placeholder="在这里记录常用命令、SQL 片段或临时笔记，自动持久化到插件专属存储..."></textarea>
    <div class="bar">
      <span id="status">已就绪</span>
      <button id="saveBtn" class="btn" type="button">立即保存</button>
    </div>
  </div>
  <script>
    const editor = document.getElementById("editor");
    const statusEl = document.getElementById("status");
    const sysBadge = document.getElementById("sysBadge");

    async function init() {
      try {
        const info = await window.DevToolsHost.call("system.info", {});
        sysBadge.textContent = (info.os || "unknown") + " / " + (info.arch || "");
      } catch (e) { sysBadge.textContent = "系统信息未授权"; }

      try {
        const saved = await window.DevToolsHost.storage.get("scratchpad");
        if (typeof saved === "string") editor.value = saved;
      } catch (e) { statusEl.textContent = "读取存储失败: " + e.message; }
    }

    async function save() {
      try {
        await window.DevToolsHost.storage.set("scratchpad", editor.value);
        statusEl.textContent = "已保存于 " + new Date().toTimeString().slice(0, 8);
      } catch (e) { statusEl.textContent = "保存失败: " + e.message; }
    }

    document.getElementById("saveBtn").addEventListener("click", save);
    let t = null;
    editor.addEventListener("input", () => {
      clearTimeout(t);
      t = setTimeout(save, 600);
    });
    init();
  </script>
</body>
</html>
"#;

            fs::write(
                dir.join("plugin.json"),
                serde_json::to_string_pretty(&manifest).unwrap_or_default(),
            )
            .map_err(|e| format!("写入 plugin.json 失败: {e}"))?;
            fs::write(ui_dir.join("index.html"), html)
                .map_err(|e| format!("写入 ui/index.html 失败: {e}"))?;
        }
        "node-toolbox" => {
            let dir = root.join("ext-node-codec");
            fs::create_dir_all(&dir).map_err(|e| format!("创建示例插件目录失败: {e}"))?;

            let manifest = serde_json::json!({
                "manifestVersion": 2,
                "id": "ext.node-codec",
                "name": "编码与哈希工具 (Node RPC 插件)",
                "version": "1.0.0",
                "description": "演示通过 Node.js 子进程 JSON-RPC 2.0 扩展的外部插件：支持 JSON 美化、SHA-256 哈希、URL 编解码。",
                "author": "DevTools SDK",
                "kind": "rpc_tool",
                "category": "文本工具",
                "icon": "code",
                "order": 210,
                "platforms": ["windows", "macos", "linux"],
                "permissions": ["rpc:stdio", "text:transform"],
                "entryCommand": ["node", "index.js"],
                "actions": [
                    { "id": "json_format", "name": "JSON 格式化", "description": "校验并格式化 JSON 文本", "inputPlaceholder": "{\"hello\":\"devtools\"}" },
                    { "id": "sha256", "name": "SHA-256 哈希", "description": "计算输入文本的 SHA-256 摘要", "inputPlaceholder": "输入任意字符串" },
                    { "id": "url_encode", "name": "URL 编码", "description": "执行 encodeURIComponent", "inputPlaceholder": "输入需要编码的文本" },
                    { "id": "url_decode", "name": "URL 解码", "description": "执行 decodeURIComponent", "inputPlaceholder": "输入需要解码的文本" }
                ]
            });

            let script = r#"const crypto = require('crypto');
let raw = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', chunk => { raw += chunk; });
process.stdin.on('end', () => {
  try {
    const req = JSON.parse(raw.trim() || '{}');
    const method = req.method || '';
    const input = (req.params && req.params.input) ? String(req.params.input) : '';
    let result = '';
    if (method === 'json_format') {
      result = JSON.stringify(JSON.parse(input), null, 2);
    } else if (method === 'sha256') {
      result = crypto.createHash('sha256').update(input, 'utf8').digest('hex');
    } else if (method === 'url_encode') {
      result = encodeURIComponent(input);
    } else if (method === 'url_decode') {
      result = decodeURIComponent(input);
    } else {
      throw new Error('未知方法: ' + method);
    }
    process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: req.id ?? 1, result }) + '\n');
  } catch (err) {
    process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: 1, error: { code: -32000, message: err.message } }) + '\n');
  }
});
"#;
            fs::write(
                dir.join("plugin.json"),
                serde_json::to_string_pretty(&manifest).unwrap_or_default(),
            )
            .map_err(|e| format!("写入 plugin.json 失败: {e}"))?;
            fs::write(dir.join("index.js"), script)
                .map_err(|e| format!("写入 index.js 失败: {e}"))?;
        }
        _ => {
            let dir = root.join("ext-python-toolbox");
            fs::create_dir_all(&dir).map_err(|e| format!("创建示例插件目录失败: {e}"))?;

            let manifest = serde_json::json!({
                "manifestVersion": 2,
                "id": "ext.python-toolbox",
                "name": "文本与时间工具箱 (Python RPC 插件)",
                "version": "1.0.0",
                "description": "演示跨平台分系统入口命令（Windows 用 python，macOS/Linux 用 python3）的 JSON-RPC 2.0 外部插件。",
                "author": "DevTools SDK",
                "kind": "rpc_tool",
                "category": "文本工具",
                "icon": "terminal",
                "order": 200,
                "platforms": ["windows", "macos", "linux"],
                "permissions": ["rpc:stdio", "text:transform"],
                "entryCommands": {
                    "windows": ["python", "main.py"],
                    "macos": ["python3", "main.py"],
                    "linux": ["python3", "main.py"]
                },
                "actions": [
                    { "id": "json_format", "name": "JSON 格式化", "description": "校验并美化 JSON 字符串", "inputPlaceholder": "{\"name\":\"DevTools\",\"plugin\":true}" },
                    { "id": "base64_encode", "name": "Base64 编码", "description": "将文本编码为 Base64", "inputPlaceholder": "输入明文内容" },
                    { "id": "base64_decode", "name": "Base64 解码", "description": "将 Base64 解码为 UTF-8 文本", "inputPlaceholder": "输入 Base64 字符串" },
                    { "id": "uuid_gen", "name": "批量生成 UUID", "description": "生成 5 个随机 UUID v4（无需输入）", "inputPlaceholder": "留空直接执行" },
                    { "id": "timestamp", "name": "时间戳/当前时间", "description": "留空返回当前时间，输入秒/毫秒时间戳转为本地时间", "inputPlaceholder": "留空或输入 Unix 时间戳" }
                ]
            });

            let script = r#"import base64
import datetime
import json
import sys
import uuid

def handle(method: str, text: str) -> str:
    if method == "json_format":
        return json.dumps(json.loads(text), ensure_ascii=False, indent=2)
    if method == "base64_encode":
        return base64.b64encode(text.encode("utf-8")).decode("ascii")
    if method == "base64_decode":
        return base64.b64decode(text.strip()).decode("utf-8")
    if method == "uuid_gen":
        return "\n".join(str(uuid.uuid4()) for _ in range(5))
    if method == "timestamp":
        s = text.strip()
        if not s:
            now = datetime.datetime.now()
            return f"本地时间: {now.strftime('%Y-%m-%d %H:%M:%S')}\n秒级时间戳: {int(now.timestamp())}\n毫秒时间戳: {int(now.timestamp() * 1000)}"
        val = float(s)
        if val > 1e11:
            val /= 1000.0
        dt = datetime.datetime.fromtimestamp(val)
        return f"解析结果: {dt.strftime('%Y-%m-%d %H:%M:%S')}"
    raise ValueError(f"未知方法: {method}")

def main():
    raw = sys.stdin.read().strip()
    try:
        req = json.loads(raw or "{}")
        req_id = req.get("id", 1)
        method = req.get("method", "")
        text = (req.get("params") or {}).get("input", "")
        res = handle(method, str(text))
        print(json.dumps({"jsonrpc": "2.0", "id": req_id, "result": res}, ensure_ascii=False))
    except Exception as exc:
        print(json.dumps({"jsonrpc": "2.0", "id": 1, "error": {"code": -32000, "message": str(exc)}}, ensure_ascii=False))

if __name__ == "__main__":
    main()
"#;
            fs::write(
                dir.join("plugin.json"),
                serde_json::to_string_pretty(&manifest).unwrap_or_default(),
            )
            .map_err(|e| format!("写入 plugin.json 失败: {e}"))?;
            fs::write(dir.join("main.py"), script)
                .map_err(|e| format!("写入 main.py 失败: {e}"))?;
        }
    }

    Ok(list_plugins())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_safe_subpath_blocks_traversal() {
        let base = Path::new("C:/plugins/demo");
        assert!(resolve_safe_subpath(base, "ui/index.html").is_ok());
        assert!(resolve_safe_subpath(base, "../secret.txt").is_err());
        assert!(resolve_safe_subpath(base, "ui/../../secret.txt").is_err());
    }

    #[test]
    fn platform_normalization_and_matching() {
        assert_eq!(normalize_platform("win64"), "windows");
        assert_eq!(normalize_platform("darwin"), "macos");
        assert_eq!(normalize_platform("all"), "*");
        assert!(is_supported_on_current_os(&[]));
        assert!(is_supported_on_current_os(&["*".into()]));
        assert!(is_supported_on_current_os(&[current_os_name().into()]));
    }

    #[test]
    fn parse_rpc_line_handles_result_and_error() {
        let ok = parse_rpc_line(r#"{"jsonrpc":"2.0","id":1,"result":{"output":"hello"}}"#, "", true, 3);
        assert!(ok.ok);
        assert_eq!(ok.output, "hello");
        assert_eq!(ok.duration_ms, 3);

        let err = parse_rpc_line(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"boom"}}"#, "", true, 5);
        assert!(!err.ok);
        assert_eq!(err.output, "boom");
    }

    #[test]
    fn newest_mtime_detects_nested_src_files() {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("devtools-mtime-test-{ts}"));
        let nested = dir.join("sub");
        fs::create_dir_all(&nested).unwrap();
        let f = nested.join("mod.rs");
        fs::write(&f, "pub fn a() {}").unwrap();
        let mtime = newest_mtime_in_dir(&dir);
        assert!(mtime.is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
