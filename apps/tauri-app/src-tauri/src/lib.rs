use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use devtools_app_service::AppService;
use devtools_core::{
    AppSettings, AppUpdateCheckResult, ApproveSubmissionRequest, MarketFetchResult, MarketSource,
    PluginInvokeResult, PluginPackageResult, PluginRecord, PluginSubmissionDraft,
    PluginSubmissionItem, PublishRequest, PublishTargetResult, PublisherConfig,
    RejectSubmissionRequest, ReviewDownloadResult, SubmissionSubmitResult,
};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

type SharedService = Arc<AppService>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginTrayMenuItem {
    id: String,
    label: String,
}

#[derive(Default)]
struct TrayMenuRegistry {
    items: Mutex<BTreeMap<String, Vec<PluginTrayMenuItem>>>,
}

fn rebuild_tray_menu(app: &AppHandle, registry: &TrayMenuRegistry) {
    let Ok(show_item) = MenuItem::with_id(app, "host:show", "显示主窗口", true, None::<&str>) else {
        return;
    };
    let Ok(quit_item) = MenuItem::with_id(app, "host:quit", "退出工具箱", true, None::<&str>) else {
        return;
    };
    let Ok(menu) = Menu::new(app) else {
        return;
    };
    let _ = menu.append(&show_item);

    if let Ok(map) = registry.items.lock() {
        let has_plugin_items = map.values().any(|list| !list.is_empty());
        if has_plugin_items {
            if let Ok(sep) = PredefinedMenuItem::separator(app) {
                let _ = menu.append(&sep);
            }
            for (plugin_id, list) in map.iter() {
                for it in list {
                    let full_id = format!("plugin::{plugin_id}::{}", it.id);
                    if let Ok(mi) = MenuItem::with_id(app, full_id, &it.label, true, None::<&str>) {
                        let _ = menu.append(&mi);
                    }
                }
            }
        }
    }

    if let Ok(sep) = PredefinedMenuItem::separator(app) {
        let _ = menu.append(&sep);
    }
    let _ = menu.append(&quit_item);

    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_menu(Some(menu));
    }
}

#[tauri::command]
async fn get_autostart_enabled(service: State<'_, SharedService>) -> Result<bool, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.get_autostart_enabled()).await
}

#[tauri::command]
async fn set_autostart_enabled(
    service: State<'_, SharedService>,
    enabled: bool,
) -> Result<bool, String> {
    let svc = Arc::clone(&service);
    run_blocking(move || svc.set_autostart_enabled(enabled).map_err(|e| e.to_string())).await?
}

#[tauri::command]
fn set_plugin_tray_items(
    app: AppHandle,
    service: State<'_, SharedService>,
    registry: State<'_, TrayMenuRegistry>,
    plugin_id: String,
    items: Vec<PluginTrayMenuItem>,
) -> Result<(), String> {
    let plugin = service
        .list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;
    let allowed = plugin
        .permissions
        .iter()
        .any(|p| p == "tray:menu" || p == "*");
    if !allowed {
        return Err(format!("权限拒绝：插件「{}」未声明 tray:menu 权限", plugin.name));
    }
    if let Ok(mut map) = registry.items.lock() {
        if items.is_empty() {
            map.remove(&plugin_id);
        } else {
            map.insert(plugin_id, items);
        }
    }
    rebuild_tray_menu(&app, &registry);
    Ok(())
}

#[tauri::command]
fn open_plugin_window(
    app: AppHandle,
    service: State<'_, SharedService>,
    plugin_id: String,
    label: Option<String>,
    title: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    always_on_top: Option<bool>,
    decorations: Option<bool>,
) -> Result<String, String> {
    let plugin = service
        .list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;
    let allowed = plugin
        .permissions
        .iter()
        .any(|p| p == "window:open" || p == "*");
    if !allowed {
        return Err(format!("权限拒绝：插件「{}」未声明 window:open 权限", plugin.name));
    }

    let safe_label = {
        let raw = label
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("plugin-{}", plugin.id.replace('.', "-")));
        raw.chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect::<String>()
    };

    if let Some(existing) = app.get_webview_window(&safe_label) {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(safe_label);
    }

    let url_str = format!("index.html?pluginWindow={}", plugin.id);
    let win_title = title.unwrap_or_else(|| plugin.name.clone());
    WebviewWindowBuilder::new(&app, &safe_label, WebviewUrl::App(url_str.into()))
        .title(&win_title)
        .inner_size(width.unwrap_or(420.0).max(160.0), height.unwrap_or(320.0).max(100.0))
        .always_on_top(always_on_top.unwrap_or(false))
        .decorations(decorations.unwrap_or(true))
        .resizable(true)
        .center()
        .build()
        .map_err(|e| format!("创建插件独立窗口失败: {e}"))?;

    Ok(safe_label)
}

#[tauri::command]
fn close_plugin_window(
    app: AppHandle,
    service: State<'_, SharedService>,
    plugin_id: String,
    label: String,
) -> Result<(), String> {
    let plugin = service
        .list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;
    let allowed = plugin
        .permissions
        .iter()
        .any(|p| p == "window:open" || p == "*");
    if !allowed {
        return Err(format!("权限拒绝：插件「{}」未声明 window:open 权限", plugin.name));
    }
    let safe_label: String = label
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    if safe_label.is_empty() || safe_label.eq_ignore_ascii_case("main") {
        return Err("禁止插件关闭主窗口 (main)".into());
    }
    if let Some(win) = app.get_webview_window(&safe_label) {
        let _ = win.close();
    }
    Ok(())
}

#[tauri::command]
fn emit_plugin_bus_event(
    app: AppHandle,
    service: State<'_, SharedService>,
    plugin_id: String,
    event_name: String,
    payload: serde_json::Value,
) -> Result<(), String> {
    let plugin = service
        .list_plugins()
        .into_iter()
        .find(|p| p.id == plugin_id)
        .ok_or_else(|| format!("未找到插件: {plugin_id}"))?;
    let allowed = plugin
        .permissions
        .iter()
        .any(|p| p == "events:bus" || p == "*");
    if !allowed {
        return Err(format!("权限拒绝：插件「{}」未声明 events:bus 权限", plugin.name));
    }
    app.emit(
        "plugin-bus-event",
        serde_json::json!({
            "sourcePluginId": plugin_id,
            "eventName": event_name,
            "payload": payload,
        }),
    )
    .map_err(|e| format!("广播跨窗口事件失败: {e}"))
}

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
async fn reload_plugins(
    app: AppHandle,
    service: State<'_, SharedService>,
) -> Result<Vec<PluginRecord>, String> {
    let svc = Arc::clone(&service);
    let list = run_blocking(move || svc.reload_plugins()).await?;
    let _ = app.emit("plugins-reloaded", serde_json::json!({ "count": list.len() }));
    Ok(list)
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
    let startup_service = Arc::clone(&shared_service);

    tauri::Builder::default()
        .manage(shared_service)
        .manage(TrayMenuRegistry::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            let registry = app.state::<TrayMenuRegistry>();

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("工具箱 (DevTools)")
                .on_menu_event(move |app, event| {
                    let id = event.id().as_ref().to_string();
                    if id == "host:show" {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    } else if id == "host:quit" {
                        app.exit(0);
                    } else if let Some(rest) = id.strip_prefix("plugin::") {
                        if let Some((plugin_id, item_id)) = rest.split_once("::") {
                            let _ = app.emit(
                                "tray-menu-click",
                                serde_json::json!({
                                    "pluginId": plugin_id,
                                    "itemId": item_id,
                                }),
                            );
                        }
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);
            rebuild_tray_menu(&handle, &registry);

            // Spawn background daemon plugins declaring `autoStart: true` + `persistent: true` + `background:daemon`
            let bg_svc = Arc::clone(&startup_service);
            std::thread::spawn(move || {
                let _ = bg_svc.start_autostart_plugins();
            });

            Ok(())
        })
        .on_window_event(move |window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let settings = close_service.get_app_settings();
                if settings.close_behavior.as_str() == "tray" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_app_settings,
            save_app_settings,
            clear_download_cache,
            open_data_dir,
            check_app_update,
            get_autostart_enabled,
            set_autostart_enabled,
            set_plugin_tray_items,
            open_plugin_window,
            close_plugin_window,
            emit_plugin_bus_event,
            list_plugins,
            reload_plugins,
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
