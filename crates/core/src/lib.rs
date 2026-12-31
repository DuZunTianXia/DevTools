use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("未找到目标项: {0}")]
    NotFound(String),
    #[error("操作无效: {0}")]
    InvalidOperation(String),
    #[error("系统执行失败: {0}")]
    System(String),
}

// ---- App Settings ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub data_root: String,
    pub http_proxy: String,
    pub close_behavior: String,
    pub cache_size_mb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateAsset {
    pub name: String,
    pub download_url: String,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub source: Option<String>,
    pub release_url: Option<String>,
    pub release_notes: Option<String>,
    #[serde(default)]
    pub assets: Vec<AppUpdateAsset>,
    pub error: Option<String>,
}

// ---- Microkernel Plugin System ----

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginActionDef {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub input_placeholder: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginUiSpec {
    pub entry: String,
    #[serde(default = "default_ui_mode")]
    pub mode: String,
}

fn default_ui_mode() -> String {
    "sandbox_iframe".into()
}

fn default_manifest_version() -> u32 {
    2
}

fn default_plugin_order() -> i32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSettingOption {
    pub label: String,
    pub value: String,
}

fn default_setting_type() -> String {
    "string".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSettingField {
    pub key: String,
    pub label: String,
    /// "string" | "number" | "boolean" | "select" | "textarea" | "password"
    #[serde(rename = "type", default = "default_setting_type")]
    pub field_type: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(default)]
    pub default: serde_json::Value,
    #[serde(default)]
    pub options: Vec<PluginSettingOption>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRecord {
    #[serde(default = "default_manifest_version")]
    pub manifest_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    /// "ui_tool" | "rpc_tool" | "hybrid"
    pub kind: String,
    pub category: String,
    pub builtin: bool,
    pub enabled: bool,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default = "default_plugin_order")]
    pub order: i32,
    pub nav_label: Option<String>,
    #[serde(default)]
    pub ui: Option<PluginUiSpec>,
    /// Supported operating systems: ["windows", "macos", "linux"] or ["*"]
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default = "default_true")]
    pub supported_on_current_os: bool,
    #[serde(default)]
    pub current_os: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub entry_command: Option<Vec<String>>,
    #[serde(default)]
    pub entry_commands: Option<HashMap<String, Vec<String>>>,
    #[serde(default)]
    pub persistent: bool,
    #[serde(default)]
    pub auto_start: bool,
    #[serde(default)]
    pub actions: Vec<PluginActionDef>,
    #[serde(default)]
    pub settings_schema: Vec<PluginSettingField>,
    #[serde(default)]
    pub plugin_dir: Option<String>,
    /// True for open-source plugins, false for closed-source/precompiled packages.
    #[serde(default)]
    pub open_source: Option<bool>,
    /// "precompiled" | "source" | "ui_only"
    #[serde(default)]
    pub distribution: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub repo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInvokeResult {
    pub ok: bool,
    pub output: String,
    pub duration_ms: u64,
    pub stderr: Option<String>,
}

// ---- Plugin Marketplace & Packaging ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSource {
    pub id: String,
    pub name: String,
    /// GitHub Raw registry.json URL or local filesystem path to registry.json
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketPluginItem {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub category: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_true")]
    pub open_source: bool,
    #[serde(default)]
    pub distribution: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub repo_url: Option<String>,
    #[serde(default)]
    pub changelog: Option<String>,
    /// OS-specific package URLs (.dtplugin / .zip), e.g. {"windows":"...", "macos":"...", "linux":"...", "*":"..."}
    #[serde(default)]
    pub downloads: HashMap<String, String>,
    /// Optional OS-specific SHA-256 hex checksums matching `downloads` keys
    #[serde(default)]
    pub checksums: HashMap<String, String>,
    /// Resolved download URL for the current OS
    #[serde(default)]
    pub resolved_download_url: Option<String>,
    /// Resolved expected SHA-256 checksum for the current OS (if provided by registry)
    #[serde(default)]
    pub resolved_sha256: Option<String>,
    #[serde(default)]
    pub source_name: String,
    #[serde(default)]
    pub installed_version: Option<String>,
    #[serde(default)]
    pub has_update: bool,
    #[serde(default = "default_true")]
    pub supported_on_current_os: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketFetchResult {
    pub sources_checked: usize,
    pub plugins: Vec<MarketPluginItem>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPackageResult {
    pub output_path: String,
    pub size_bytes: u64,
    pub plugin_id: String,
    pub version: String,
    #[serde(default)]
    pub sha256: Option<String>,
}

// ---- Plugin Publisher (GitHub & Gitee) ----

fn default_branch() -> String {
    "main".into()
}

fn default_tag_prefix() -> String {
    "v".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublisherTarget {
    pub id: String,
    pub name: String,
    /// "github" | "gitee"
    pub provider: String,
    pub owner: String,
    pub repo: String,
    #[serde(default = "default_branch")]
    pub branch: String,
    /// Personal Access Token (GitHub) or access_token (Gitee), stored locally only.
    #[serde(default)]
    pub token: String,
    #[serde(default = "default_tag_prefix")]
    pub release_tag_prefix: String,
    #[serde(default)]
    pub registry_path: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PublisherConfig {
    #[serde(default)]
    pub targets: Vec<PublisherTarget>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishRequest {
    pub plugin_id: String,
    pub target_ids: Vec<String>,
    #[serde(default)]
    pub changelog: Option<String>,
    #[serde(default = "default_true")]
    pub create_release: bool,
    /// Legacy flag: if true and `platforms` is empty, publish under "*".
    #[serde(default)]
    pub universal_platform: bool,
    /// Explicitly selected target OS list: subset of ["windows", "macos", "linux"].
    #[serde(default)]
    pub platforms: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishTargetResult {
    pub target_id: String,
    pub target_name: String,
    pub provider: String,
    pub ok: bool,
    pub message: String,
    #[serde(default)]
    pub release_url: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub registry_raw_url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
}

// ---- Plugin Submission & Admin Review Workflow (GitHub & Gitee Issues) ----

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSubmissionDraft {
    pub plugin_id: String,
    /// "github" | "gitee"
    pub provider: String,
    pub owner: String,
    pub repo: String,
    pub download_url: String,
    #[serde(default)]
    pub changelog: String,
    #[serde(default)]
    pub universal_platform: bool,
    /// Optional ordinary-user Token to submit the Issue via API directly without opening a browser.
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionSubmitResult {
    pub mode: String, // "api_created" | "browser_prefill"
    pub issue_url: String,
    pub title: String,
    pub body: String,
    pub package_path: String,
    pub sha256: String,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSubmissionItem {
    pub source_target_id: String,
    pub source_target_name: String,
    pub provider: String,
    pub owner: String,
    pub repo: String,
    pub issue_number: u64,
    pub issue_url: String,
    pub title: String,
    pub issue_author: String,
    pub created_at: String,
    pub plugin_id: String,
    pub plugin_name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub category: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub kind: String,
    pub platform: String,
    pub download_url: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub changelog: String,
    pub open_source: bool,
    pub distribution: String,
    #[serde(default)]
    pub repo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewDownloadResult {
    pub file_path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub sha256_matched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApproveSubmissionRequest {
    pub submission_target_id: String,
    pub issue_number: u64,
    /// One or more configured publisher target IDs where the verified plugin will be published.
    pub publish_target_ids: Vec<String>,
    pub download_url: String,
    #[serde(default)]
    pub expected_sha256: Option<String>,
    pub plugin_id: String,
    pub plugin_name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub category: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub kind: String,
    pub platform: String,
    #[serde(default)]
    pub changelog: String,
    pub open_source: bool,
    pub distribution: String,
    #[serde(default)]
    pub repo_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectSubmissionRequest {
    pub submission_target_id: String,
    pub issue_number: u64,
    pub reason: String,
}
