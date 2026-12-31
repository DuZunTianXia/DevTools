use std::sync::Arc;

use devtools_app_service::AppService;
use devtools_core::{
    AppSettings, AppUpdateCheckResult, ApproveSubmissionRequest, MarketFetchResult, MarketSource,
    PluginInvokeResult, PluginPackageResult, PluginRecord, PluginSubmissionDraft,
    PluginSubmissionItem, PublishRequest, PublishTargetResult, PublisherConfig,
    RejectSubmissionRequest, ReviewDownloadResult, SubmissionSubmitResult,
};
use tauri::State;

type SharedService = Arc<AppService>;

async fn run_blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("后台任务执行异常: {e}"))
}

// ---- App Settings ----

#[tauri::command]
async fn get_app_settings(service: State<'_, SharedService>) -> Result<AppSettings, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.get_app_settings()).await
}

#[tauri::command]
async fn save_app_settings(
    service: State<'_, SharedService>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.save_app_settings(settings).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn clear_download_cache(service: State<'_, SharedService>) -> Result<u64, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.clear_download_cache().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn open_data_dir(service: State<'_, SharedService>) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_data_dir().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn check_app_update(
    service: State<'_, SharedService>,
) -> Result<AppUpdateCheckResult, String> {
    let svc = Arc::clone(&service);
    let current = env!("CARGO_PKG_VERSION").to_string();
    run_blocking(move || svc.check_app_update(&current)).await
}

// ---- Microkernel Plugin Host ----

#[tauri::command]
async fn list_plugins(service: State<'_, SharedService>) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.list_plugins()).await
}

#[tauri::command]
async fn set_plugin_enabled(
    service: State<'_, SharedService>,
    plugin_id: String,
    enabled: bool,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.set_plugin_enabled(&plugin_id, enabled)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn reorder_plugins(
    service: State<'_, SharedService>,
    ordered_ids: Vec<String>,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.reorder_plugins(ordered_ids).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn invoke_plugin_action(
    service: State<'_, SharedService>,
    plugin_id: String,
    action: String,
    input: String,
) -> Result<PluginInvokeResult, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.invoke_plugin_action(&plugin_id, &action, &input)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn create_sample_plugin(
    service: State<'_, SharedService>,
    template: String,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.create_sample_plugin(&template)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn uninstall_plugin(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.uninstall_plugin(&plugin_id)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn open_plugins_dir(service: State<'_, SharedService>) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_plugins_dir().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn build_plugin(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<String, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.build_plugin(&plugin_id).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn open_builtin_plugins_dir(service: State<'_, SharedService>) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_builtin_plugins_dir().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn open_docs_dir(service: State<'_, SharedService>) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_docs_dir().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn open_plugin_dir(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_plugin_dir(&plugin_id).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn read_plugin_dev_guide(
    service: State<'_, SharedService>,
) -> Result<serde_json::Value, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.read_plugin_dev_guide().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn read_plugin_market_spec(
    service: State<'_, SharedService>,
) -> Result<serde_json::Value, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.read_plugin_market_spec().map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn get_plugin_settings(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<serde_json::Value, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.get_plugin_settings(&plugin_id)).await
}

#[tauri::command]
async fn save_plugin_settings(
    service: State<'_, SharedService>,
    plugin_id: String,
    settings: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.save_plugin_settings(&plugin_id, settings)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn reset_plugin_settings(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<serde_json::Value, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.reset_plugin_settings(&plugin_id)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn read_plugin_ui_html(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<String, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.read_plugin_ui_html(&plugin_id)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn plugin_host_call(
    service: State<'_, SharedService>,
    plugin_id: String,
    method: String,
    params: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.plugin_host_call(&plugin_id, &method, params)
            .map_err(|e| e.to_string())
    })
    .await?
}

// ---- Plugin Marketplace & Closed-Source Packaging ----

#[tauri::command]
async fn list_market_sources(
    service: State<'_, SharedService>,
) -> Result<Vec<MarketSource>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.list_market_sources()).await
}

#[tauri::command]
async fn save_market_sources(
    service: State<'_, SharedService>,
    sources: Vec<MarketSource>,
) -> Result<Vec<MarketSource>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.save_market_sources(sources).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn fetch_market_plugins(
    service: State<'_, SharedService>,
) -> Result<MarketFetchResult, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.fetch_market_plugins()).await
}

#[tauri::command]
async fn install_plugin_from_url(
    service: State<'_, SharedService>,
    url: String,
    expected_sha256: Option<String>,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.install_plugin_from_url(&url, expected_sha256.as_deref())
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn install_plugin_from_local_package(
    service: State<'_, SharedService>,
    file_path: String,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.install_plugin_from_local_package(&file_path)
            .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn package_plugin(
    service: State<'_, SharedService>,
    plugin_id: String,
) -> Result<PluginPackageResult, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.package_plugin(&plugin_id).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn open_packages_dir(service: State<'_, SharedService>) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_packages_dir().map_err(|e| e.to_string())).await?
}

// ---- Plugin Publisher (GitHub & Gitee) ----

#[tauri::command]
async fn get_publisher_config(
    service: State<'_, SharedService>,
) -> Result<PublisherConfig, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.get_publisher_config()).await
}

#[tauri::command]
async fn save_publisher_config(
    service: State<'_, SharedService>,
    config: PublisherConfig,
) -> Result<PublisherConfig, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.save_publisher_config(config).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn publish_plugin(
    service: State<'_, SharedService>,
    req: PublishRequest,
) -> Result<Vec<PublishTargetResult>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.publish_plugin(req).map_err(|e| e.to_string())).await?
}

// ---- Plugin Submission & Admin Review Workflow ----

#[tauri::command]
async fn submit_plugin_submission(
    service: State<'_, SharedService>,
    draft: PluginSubmissionDraft,
) -> Result<SubmissionSubmitResult, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.submit_plugin_submission(draft).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn list_manageable_target_ids(
    service: State<'_, SharedService>,
) -> Result<Vec<String>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.list_manageable_target_ids()).await
}

#[tauri::command]
async fn list_pending_submissions(
    service: State<'_, SharedService>,
    target_ids: Option<Vec<String>>,
) -> Result<Vec<PluginSubmissionItem>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.list_pending_submissions(target_ids).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn download_submission_for_review(
    service: State<'_, SharedService>,
    download_url: String,
    expected_sha256: Option<String>,
    plugin_id: String,
    version: String,
) -> Result<ReviewDownloadResult, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || {
        svc.download_submission_for_review(
            &download_url,
            expected_sha256.as_deref(),
            &plugin_id,
            &version,
        )
        .map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn approve_and_merge_submission(
    service: State<'_, SharedService>,
    req: ApproveSubmissionRequest,
) -> Result<Vec<PublishTargetResult>, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.approve_and_merge_submission(req).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn reject_submission(
    service: State<'_, SharedService>,
    req: RejectSubmissionRequest,
) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.reject_submission(req).map_err(|e| e.to_string())).await?
}

#[tauri::command]
async fn open_reviews_dir(service: State<'_, SharedService>) -> Result<(), String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.open_reviews_dir().map_err(|e| e.to_string())).await?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared_service = Arc::new(AppService::new());
    let close_service = Arc::clone(&shared_service);

    tauri::Builder::default()
        .manage(shared_service)
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let settings = close_service.get_app_settings();
                if settings.close_behavior.as_str() == "tray" {
                    api.prevent_close();
                    let _ = window.minimize();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_settings,
            save_app_settings,
            clear_download_cache,
            open_data_dir,
            check_app_update,
            list_plugins,
            set_plugin_enabled,
            reorder_plugins,
            invoke_plugin_action,
            create_sample_plugin,
            uninstall_plugin,
            open_plugins_dir,
            build_plugin,
            open_builtin_plugins_dir,
            open_docs_dir,
            open_plugin_dir,
            read_plugin_dev_guide,
            read_plugin_market_spec,
            get_plugin_settings,
            save_plugin_settings,
            reset_plugin_settings,
            read_plugin_ui_html,
            plugin_host_call,
            list_market_sources,
            save_market_sources,
            fetch_market_plugins,
            install_plugin_from_url,
            install_plugin_from_local_package,
            package_plugin,
            open_packages_dir,
            get_publisher_config,
            save_publisher_config,
            publish_plugin,
            submit_plugin_submission,
            list_manageable_target_ids,
            list_pending_submissions,
            download_submission_for_review,
            approve_and_merge_submission,
            reject_submission,
            open_reviews_dir,
        ])
        .run(tauri::generate_context!())
        .expect("启动工具箱应用失败");
}
