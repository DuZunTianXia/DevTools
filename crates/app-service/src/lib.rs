use devtools_core::CoreError;

/// Pure microkernel plugin-host application service facade.
pub struct AppService;

impl Default for AppService {
    fn default() -> Self {
        Self::new()
    }
}

impl AppService {
    pub fn new() -> Self {
        Self
    }

    // ---- App Settings ----

    pub fn get_app_settings(&self) -> devtools_core::AppSettings {
        devtools_platform::app_settings::get_settings()
    }

    pub fn save_app_settings(
        &self,
        settings: devtools_core::AppSettings,
    ) -> Result<devtools_core::AppSettings, CoreError> {
        devtools_platform::app_settings::save_settings(settings).map_err(CoreError::System)
    }

    pub fn clear_download_cache(&self) -> Result<u64, CoreError> {
        devtools_platform::app_settings::clear_download_cache().map_err(CoreError::System)
    }

    pub fn open_data_dir(&self) -> Result<(), CoreError> {
        devtools_platform::app_settings::open_data_dir().map_err(CoreError::System)
    }

    pub fn check_app_update(&self, current_version: &str) -> devtools_core::AppUpdateCheckResult {
        devtools_platform::app_settings::check_app_update(current_version)
    }

    pub fn get_autostart_enabled(&self) -> bool {
        devtools_platform::app_settings::get_autostart_enabled()
    }

    pub fn set_autostart_enabled(&self, enabled: bool) -> Result<bool, CoreError> {
        devtools_platform::app_settings::set_autostart_enabled(enabled).map_err(CoreError::System)
    }

    pub fn start_autostart_plugins(&self) -> Vec<String> {
        devtools_platform::plugin_host::start_autostart_plugins()
    }

    // ---- Microkernel Plugin Host ----

    pub fn list_plugins(&self) -> Vec<devtools_core::PluginRecord> {
        devtools_platform::plugin_host::list_plugins()
    }

    pub fn reload_plugins(&self) -> Vec<devtools_core::PluginRecord> {
        devtools_platform::plugin_host::reload_plugins()
    }

    pub fn set_plugin_enabled(
        &self,
        plugin_id: &str,
        enabled: bool,
    ) -> Result<Vec<devtools_core::PluginRecord>, CoreError> {
        devtools_platform::plugin_host::set_plugin_enabled(plugin_id, enabled)
            .map_err(CoreError::System)
    }

    pub fn reorder_plugins(
        &self,
        ordered_ids: Vec<String>,
    ) -> Result<Vec<devtools_core::PluginRecord>, CoreError> {
        devtools_platform::plugin_host::reorder_plugins(ordered_ids).map_err(CoreError::System)
    }

    pub fn invoke_plugin_action(
        &self,
        plugin_id: &str,
        action: &str,
        input: &str,
    ) -> Result<devtools_core::PluginInvokeResult, CoreError> {
        devtools_platform::plugin_host::invoke_plugin_action(plugin_id, action, input)
            .map_err(CoreError::System)
    }

    pub fn create_sample_plugin(
        &self,
        template: &str,
    ) -> Result<Vec<devtools_core::PluginRecord>, CoreError> {
        devtools_platform::plugin_host::create_sample_plugin(template).map_err(CoreError::System)
    }

    pub fn uninstall_plugin(
        &self,
        plugin_id: &str,
    ) -> Result<Vec<devtools_core::PluginRecord>, CoreError> {
        devtools_platform::plugin_host::uninstall_plugin(plugin_id).map_err(CoreError::System)
    }

    pub fn open_plugins_dir(&self) -> Result<(), CoreError> {
        devtools_platform::plugin_host::open_plugins_dir().map_err(CoreError::System)
    }

    pub fn build_plugin(&self, plugin_id: &str) -> Result<String, CoreError> {
        devtools_platform::plugin_host::build_plugin(plugin_id).map_err(CoreError::System)
    }

    pub fn open_builtin_plugins_dir(&self) -> Result<(), CoreError> {
        devtools_platform::plugin_host::open_builtin_plugins_dir().map_err(CoreError::System)
    }

    pub fn open_docs_dir(&self) -> Result<(), CoreError> {
        devtools_platform::plugin_host::open_docs_dir().map_err(CoreError::System)
    }

    pub fn open_plugin_dir(&self, plugin_id: &str) -> Result<(), CoreError> {
        devtools_platform::plugin_host::open_plugin_dir(plugin_id).map_err(CoreError::System)
    }

    pub fn read_plugin_dev_guide(&self) -> Result<serde_json::Value, CoreError> {
        devtools_platform::plugin_host::read_plugin_dev_guide().map_err(CoreError::System)
    }

    pub fn read_plugin_market_spec(&self) -> Result<serde_json::Value, CoreError> {
        devtools_platform::plugin_host::read_plugin_market_spec().map_err(CoreError::System)
    }

    pub fn get_plugin_settings(&self, plugin_id: &str) -> serde_json::Value {
        devtools_platform::plugin_host::get_plugin_settings(plugin_id)
    }

    pub fn save_plugin_settings(
        &self,
        plugin_id: &str,
        settings: serde_json::Value,
    ) -> Result<serde_json::Value, CoreError> {
        devtools_platform::plugin_host::save_plugin_settings(plugin_id, settings)
            .map_err(CoreError::System)
    }

    pub fn reset_plugin_settings(&self, plugin_id: &str) -> Result<serde_json::Value, CoreError> {
        devtools_platform::plugin_host::reset_plugin_settings(plugin_id)
            .map_err(CoreError::System)
    }

    pub fn read_plugin_ui_html(&self, plugin_id: &str) -> Result<String, CoreError> {
        devtools_platform::plugin_host::read_plugin_ui_html(plugin_id).map_err(CoreError::System)
    }

    // ---- Plugin Marketplace & Closed-Source Packaging ----

    pub fn list_market_sources(&self) -> Vec<devtools_core::MarketSource> {
        devtools_platform::plugin_market::list_market_sources()
    }

    pub fn save_market_sources(
        &self,
        sources: Vec<devtools_core::MarketSource>,
    ) -> Result<Vec<devtools_core::MarketSource>, CoreError> {
        devtools_platform::plugin_market::save_market_sources(sources).map_err(CoreError::System)
    }

    pub fn fetch_market_plugins(&self) -> devtools_core::MarketFetchResult {
        devtools_platform::plugin_market::fetch_market_plugins()
    }

    pub fn install_plugin_from_url(
        &self,
        url: &str,
        expected_sha256: Option<&str>,
    ) -> Result<Vec<devtools_core::PluginRecord>, CoreError> {
        devtools_platform::plugin_market::install_plugin_from_url(url, expected_sha256)
            .map_err(CoreError::System)
    }

    pub fn install_plugin_from_local_package(
        &self,
        file_path: &str,
    ) -> Result<Vec<devtools_core::PluginRecord>, CoreError> {
        devtools_platform::plugin_market::install_plugin_from_local_package(file_path)
            .map_err(CoreError::System)
    }

    pub fn package_plugin(
        &self,
        plugin_id: &str,
    ) -> Result<devtools_core::PluginPackageResult, CoreError> {
        devtools_platform::plugin_market::package_plugin(plugin_id).map_err(CoreError::System)
    }

    pub fn open_packages_dir(&self) -> Result<(), CoreError> {
        devtools_platform::plugin_market::open_packages_dir().map_err(CoreError::System)
    }

    // ---- Plugin Publisher (GitHub & Gitee) ----

    pub fn get_publisher_config(&self) -> devtools_core::PublisherConfig {
        devtools_platform::plugin_publisher::get_publisher_config()
    }

    pub fn save_publisher_config(
        &self,
        config: devtools_core::PublisherConfig,
    ) -> Result<devtools_core::PublisherConfig, CoreError> {
        devtools_platform::plugin_publisher::save_publisher_config(config).map_err(CoreError::System)
    }

    pub fn publish_plugin(
        &self,
        req: devtools_core::PublishRequest,
    ) -> Result<Vec<devtools_core::PublishTargetResult>, CoreError> {
        devtools_platform::plugin_publisher::publish_plugin(req).map_err(CoreError::System)
    }

    // ---- Plugin Submission & Admin Review Workflow ----

    pub fn submit_plugin_submission(
        &self,
        draft: devtools_core::PluginSubmissionDraft,
    ) -> Result<devtools_core::SubmissionSubmitResult, CoreError> {
        devtools_platform::plugin_review::submit_plugin_submission(draft).map_err(CoreError::System)
    }

    pub fn list_manageable_target_ids(&self) -> Vec<String> {
        devtools_platform::plugin_review::list_manageable_target_ids()
    }

    pub fn list_pending_submissions(
        &self,
        target_ids: Option<Vec<String>>,
    ) -> Result<Vec<devtools_core::PluginSubmissionItem>, CoreError> {
        devtools_platform::plugin_review::list_pending_submissions(target_ids)
            .map_err(CoreError::System)
    }

    pub fn download_submission_for_review(
        &self,
        download_url: &str,
        expected_sha256: Option<&str>,
        plugin_id: &str,
        version: &str,
    ) -> Result<devtools_core::ReviewDownloadResult, CoreError> {
        devtools_platform::plugin_review::download_submission_for_review(
            download_url,
            expected_sha256,
            plugin_id,
            version,
        )
        .map_err(CoreError::System)
    }

    pub fn approve_and_merge_submission(
        &self,
        req: devtools_core::ApproveSubmissionRequest,
    ) -> Result<Vec<devtools_core::PublishTargetResult>, CoreError> {
        devtools_platform::plugin_review::approve_and_merge_submission(req)
            .map_err(CoreError::System)
    }

    pub fn reject_submission(
        &self,
        req: devtools_core::RejectSubmissionRequest,
    ) -> Result<(), CoreError> {
        devtools_platform::plugin_review::reject_submission(req).map_err(CoreError::System)
    }

    pub fn open_reviews_dir(&self) -> Result<(), CoreError> {
        devtools_platform::plugin_review::open_reviews_dir().map_err(CoreError::System)
    }

    /// Centralized permission-enforced Host Capability Gateway for Manifest v2 plugins.
    /// Exposes strictly generic microkernel capabilities — zero domain/plugin business logic.
    pub fn plugin_host_call(
        &self,
        plugin_id: &str,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, CoreError> {
        let require = |perm: &str| {
            devtools_platform::plugin_host::check_plugin_permission(plugin_id, perm)
                .map_err(CoreError::System)
        };

        fn to_val<T: serde::Serialize>(v: T) -> Result<serde_json::Value, CoreError> {
            serde_json::to_value(v).map_err(|e| CoreError::System(format!("序列化返回失败: {e}")))
        }

        match method {
            "system.info" => {
                require("system:info")?;
                Ok(serde_json::json!({
                    "os": devtools_platform::plugin_host::current_os_name(),
                    "arch": devtools_platform::plugin_host::current_arch_name(),
                    "hostApiVersion": "2.0",
                    "pluginsDir": devtools_platform::plugin_host::plugins_root_dir().to_string_lossy().to_string(),
                }))
            }
            "system.autostart.get" => {
                require("system:autostart")?;
                Ok(serde_json::json!({
                    "enabled": self.get_autostart_enabled(),
                }))
            }
            "system.autostart.set" => {
                require("system:autostart")?;
                let enabled = params
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let now = self.set_autostart_enabled(enabled)?;
                Ok(serde_json::json!({ "enabled": now }))
            }
            "notify.send" => {
                require("notify:send")?;
                let title = params.get("title").and_then(|v| v.as_str()).unwrap_or("工具箱");
                let body = params.get("body").and_then(|v| v.as_str()).unwrap_or("");
                devtools_platform::app_settings::send_system_notification(title, body)
                    .map_err(CoreError::System)?;
                Ok(serde_json::json!({ "sent": true }))
            }
            "storage.get" => {
                require("storage:local")?;
                let key = params.get("key").and_then(|v| v.as_str()).unwrap_or("");
                Ok(devtools_platform::plugin_host::storage_get(plugin_id, key))
            }
            "storage.set" => {
                require("storage:local")?;
                let key = params.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let value = params.get("value").cloned().unwrap_or(serde_json::Value::Null);
                devtools_platform::plugin_host::storage_set(plugin_id, key, value)
                    .map_err(CoreError::System)?;
                Ok(serde_json::json!({ "saved": true }))
            }
            "storage.delete" => {
                require("storage:local")?;
                let key = params.get("key").and_then(|v| v.as_str()).unwrap_or("");
                devtools_platform::plugin_host::storage_delete(plugin_id, key)
                    .map_err(CoreError::System)?;
                Ok(serde_json::json!({ "deleted": true }))
            }
            "storage.list" => {
                require("storage:local")?;
                to_val(devtools_platform::plugin_host::storage_list(plugin_id))
            }
            "process.exec" => {
                let plugin = require("process:exec")?;
                let program = params
                    .get("program")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 program 参数".into()))?;
                let args: Vec<String> = params
                    .get("args")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let cwd = params.get("cwd").and_then(|v| v.as_str());
                devtools_platform::plugin_host::exec_plugin_command(&plugin, program, &args, cwd)
                    .map_err(CoreError::System)
            }
            "process.execElevated" => {
                let plugin = require("process:admin")?;
                let program = params
                    .get("program")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 program 参数".into()))?;
                let args: Vec<String> = params
                    .get("args")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                let cwd = params.get("cwd").and_then(|v| v.as_str());
                devtools_platform::plugin_host::exec_plugin_command_elevated(
                    &plugin, program, &args, cwd,
                )
                .map_err(CoreError::System)
            }
            "shell.openDir" => {
                require("shell:open")?;
                let path = params
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 path 参数".into()))?;
                devtools_platform::open_directory(path).map_err(CoreError::System)?;
                Ok(serde_json::json!({ "opened": true }))
            }
            "fs.readText" => {
                require("fs:read")?;
                let path = params
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 path 参数".into()))?;
                let content = std::fs::read_to_string(path)
                    .map_err(|e| CoreError::System(format!("读取文件失败: {e}")))?;
                Ok(serde_json::json!({ "content": content }))
            }
            "fs.writeText" => {
                require("fs:write")?;
                let path = params
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 path 参数".into()))?;
                let content = params.get("content").and_then(|v| v.as_str()).unwrap_or("");
                if let Some(parent) = std::path::Path::new(path).parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                std::fs::write(path, content)
                    .map_err(|e| CoreError::System(format!("写入文件失败: {e}")))?;
                Ok(serde_json::json!({ "written": true }))
            }
            "fs.listDir" => {
                require("fs:read")?;
                let path = params
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 path 参数".into()))?;
                let entries = std::fs::read_dir(path)
                    .map_err(|e| CoreError::System(format!("读取目录失败: {e}")))?;
                let mut items = Vec::new();
                for entry in entries.flatten() {
                    let meta = entry.metadata().ok();
                    items.push(serde_json::json!({
                        "name": entry.file_name().to_string_lossy().to_string(),
                        "path": entry.path().to_string_lossy().to_string(),
                        "isDir": meta.as_ref().map(|m| m.is_dir()).unwrap_or(false),
                        "size": meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    }));
                }
                Ok(serde_json::Value::Array(items))
            }
            "fs.exists" => {
                require("fs:read")?;
                let path = params
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 path 参数".into()))?;
                let p = std::path::Path::new(path);
                Ok(serde_json::json!({
                    "exists": p.exists(),
                    "isDir": p.is_dir(),
                    "isFile": p.is_file(),
                }))
            }
            "settings.getAll" => Ok(self.get_plugin_settings(plugin_id)),
            "settings.get" => {
                let key = params.get("key").and_then(|v| v.as_str()).unwrap_or("");
                let all = self.get_plugin_settings(plugin_id);
                Ok(all.get(key).cloned().unwrap_or(serde_json::Value::Null))
            }
            "settings.set" => {
                let key = params
                    .get("key")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 key 参数".into()))?;
                let value = params.get("value").cloned().unwrap_or(serde_json::Value::Null);
                let mut current = self.get_plugin_settings(plugin_id);
                if let Some(map) = current.as_object_mut() {
                    map.insert(key.to_string(), value);
                }
                self.save_plugin_settings(plugin_id, current)
            }
            "plugins.list" => {
                if require("plugins:call").is_err() {
                    require("plugins:discover")?;
                }
                let items: Vec<serde_json::Value> = self
                    .list_plugins()
                    .into_iter()
                    .map(|p| {
                        serde_json::json!({
                            "id": p.id,
                            "name": p.name,
                            "version": p.version,
                            "kind": p.kind,
                            "category": p.category,
                            "enabled": p.enabled,
                            "supportedOnCurrentOs": p.supported_on_current_os,
                            "persistent": p.persistent,
                            "hasUi": p.ui.is_some(),
                            "tags": p.tags,
                            "actions": p.actions,
                        })
                    })
                    .collect();
                Ok(serde_json::Value::Array(items))
            }
            "plugins.invoke" => {
                require("plugins:call")?;
                let target_plugin_id = params
                    .get("pluginId")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 pluginId 参数".into()))?;
                let action_id = params
                    .get("actionId")
                    .or_else(|| params.get("action"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::System("缺少 actionId 参数".into()))?;
                let input = params
                    .get("input")
                    .map(|v| {
                        if let Some(s) = v.as_str() {
                            s.to_string()
                        } else {
                            v.to_string()
                        }
                    })
                    .unwrap_or_default();
                let res = self.invoke_plugin_action(target_plugin_id, action_id, &input)?;
                to_val(res)
            }
            other => Err(CoreError::InvalidOperation(format!(
                "宿主网关不支持的方法: {other}"
            ))),
        }
    }
}
