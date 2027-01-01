import {
  AppSettings,
  AppUpdateCheckResult,
  ApproveSubmissionRequest,
  MarketFetchResult,
  MarketSource,
  PluginInvokeResult,
  PluginPackageResult,
  PluginRecord,
  PluginSubmissionDraft,
  PluginSubmissionItem,
  PublishRequest,
  PublishTargetResult,
  PublisherConfig,
  RejectSubmissionRequest,
  ReviewDownloadResult,
  SubmissionSubmitResult,
} from "../types/domain";

const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function tauriInvoke<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(
      "当前处于浏览器预览模式，请运行 npm run tauri dev 启动桌面端以访问本机插件宿主"
    );
  }
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const apiBridge = {
  isDesktop(): boolean {
    return isTauriRuntime();
  },

  // ---- App Settings ----

  async getAppSettings(): Promise<AppSettings> {
    return tauriInvoke<AppSettings>("get_app_settings");
  },

  async saveAppSettings(settings: AppSettings): Promise<AppSettings> {
    return tauriInvoke<AppSettings>("save_app_settings", { settings });
  },

  async clearDownloadCache(): Promise<number> {
    return tauriInvoke<number>("clear_download_cache");
  },

  async openDataDir(): Promise<void> {
    await tauriInvoke<void>("open_data_dir");
  },

  async checkAppUpdate(): Promise<AppUpdateCheckResult> {
    return tauriInvoke<AppUpdateCheckResult>("check_app_update");
  },

  async getAutostartEnabled(): Promise<boolean> {
    return tauriInvoke<boolean>("get_autostart_enabled");
  },

  async setAutostartEnabled(enabled: boolean): Promise<boolean> {
    return tauriInvoke<boolean>("set_autostart_enabled", { enabled });
  },

  async setPluginTrayItems(
    pluginId: string,
    items: Array<{ id: string; label: string }>
  ): Promise<void> {
    await tauriInvoke<void>("set_plugin_tray_items", { pluginId, items });
  },

  async openPluginWindow(opts: {
    pluginId: string;
    label?: string;
    title?: string;
    width?: number;
    height?: number;
    alwaysOnTop?: boolean;
    decorations?: boolean;
  }): Promise<string> {
    return tauriInvoke<string>("open_plugin_window", opts);
  },

  async closePluginWindow(pluginId: string, label: string): Promise<void> {
    await tauriInvoke<void>("close_plugin_window", { pluginId, label });
  },

  async emitPluginBusEvent(
    pluginId: string,
    eventName: string,
    payload: unknown
  ): Promise<void> {
    await tauriInvoke<void>("emit_plugin_bus_event", {
      pluginId,
      eventName,
      payload: payload ?? null,
    });
  },

  // ---- Microkernel Plugin Host ----

  async listPlugins(): Promise<PluginRecord[]> {
    if (!isTauriRuntime()) return [];
    return tauriInvoke<PluginRecord[]>("list_plugins");
  },

  async reloadPlugins(): Promise<PluginRecord[]> {
    if (!isTauriRuntime()) return [];
    return tauriInvoke<PluginRecord[]>("reload_plugins");
  },

  async setPluginEnabled(
    pluginId: string,
    enabled: boolean
  ): Promise<PluginRecord[]> {
    return tauriInvoke<PluginRecord[]>("set_plugin_enabled", {
      pluginId,
      enabled,
    });
  },

  async reorderPlugins(orderedIds: string[]): Promise<PluginRecord[]> {
    return tauriInvoke<PluginRecord[]>("reorder_plugins", { orderedIds });
  },

  async invokePluginAction(
    pluginId: string,
    action: string,
    input: string
  ): Promise<PluginInvokeResult> {
    return tauriInvoke<PluginInvokeResult>("invoke_plugin_action", {
      pluginId,
      action,
      input,
    });
  },

  async createSamplePlugin(
    template: "rust-native" | "python-toolbox" | "node-toolbox" | "hybrid-ui"
  ): Promise<PluginRecord[]> {
    return tauriInvoke<PluginRecord[]>("create_sample_plugin", { template });
  },

  async uninstallPlugin(pluginId: string): Promise<PluginRecord[]> {
    return tauriInvoke<PluginRecord[]>("uninstall_plugin", { pluginId });
  },

  async openPluginsDir(): Promise<void> {
    await tauriInvoke<void>("open_plugins_dir");
  },

  async openDocsDir(): Promise<void> {
    await tauriInvoke<void>("open_docs_dir");
  },

  async openPluginDir(pluginId: string): Promise<void> {
    await tauriInvoke<void>("open_plugin_dir", { pluginId });
  },

  async readPluginDevGuide(): Promise<{ path: string; content: string }> {
    return tauriInvoke<{ path: string; content: string }>(
      "read_plugin_dev_guide"
    );
  },

  async readPluginMarketSpec(): Promise<{ path: string; content: string }> {
    return tauriInvoke<{ path: string; content: string }>(
      "read_plugin_market_spec"
    );
  },

  async getPluginSettings(pluginId: string): Promise<Record<string, unknown>> {
    return tauriInvoke<Record<string, unknown>>("get_plugin_settings", {
      pluginId,
    });
  },

  async savePluginSettings(
    pluginId: string,
    settings: Record<string, unknown>
  ): Promise<Record<string, unknown>> {
    return tauriInvoke<Record<string, unknown>>("save_plugin_settings", {
      pluginId,
      settings,
    });
  },

  async resetPluginSettings(
    pluginId: string
  ): Promise<Record<string, unknown>> {
    return tauriInvoke<Record<string, unknown>>("reset_plugin_settings", {
      pluginId,
    });
  },

  async buildPlugin(pluginId: string): Promise<string> {
    return tauriInvoke<string>("build_plugin", { pluginId });
  },

  async readPluginUiHtml(pluginId: string): Promise<string> {
    return tauriInvoke<string>("read_plugin_ui_html", { pluginId });
  },

  async pluginHostCall<T = unknown>(
    pluginId: string,
    method: string,
    params: Record<string, unknown> = {}
  ): Promise<T> {
    return tauriInvoke<T>("plugin_host_call", { pluginId, method, params });
  },

  // ---- Plugin Marketplace & Closed-Source Packaging ----

  async listMarketSources(): Promise<MarketSource[]> {
    if (!isTauriRuntime()) return [];
    return tauriInvoke<MarketSource[]>("list_market_sources");
  },

  async saveMarketSources(sources: MarketSource[]): Promise<MarketSource[]> {
    return tauriInvoke<MarketSource[]>("save_market_sources", { sources });
  },

  async fetchMarketPlugins(): Promise<MarketFetchResult> {
    if (!isTauriRuntime()) {
      return { sourcesChecked: 0, plugins: [], errors: [] };
    }
    return tauriInvoke<MarketFetchResult>("fetch_market_plugins");
  },

  async installPluginFromUrl(
    url: string,
    expectedSha256?: string | null
  ): Promise<PluginRecord[]> {
    return tauriInvoke<PluginRecord[]>("install_plugin_from_url", {
      url,
      expectedSha256: expectedSha256 ?? null,
    });
  },

  async installPluginFromLocalPackage(
    filePath: string
  ): Promise<PluginRecord[]> {
    return tauriInvoke<PluginRecord[]>("install_plugin_from_local_package", {
      filePath,
    });
  },

  async packagePlugin(pluginId: string): Promise<PluginPackageResult> {
    return tauriInvoke<PluginPackageResult>("package_plugin", { pluginId });
  },

  async openPackagesDir(): Promise<void> {
    await tauriInvoke<void>("open_packages_dir");
  },

  // ---- Plugin Publisher (GitHub & Gitee) ----
  async getPublisherConfig(): Promise<PublisherConfig> {
    return tauriInvoke<PublisherConfig>("get_publisher_config");
  },

  async savePublisherConfig(config: PublisherConfig): Promise<PublisherConfig> {
    return tauriInvoke<PublisherConfig>("save_publisher_config", { config });
  },

  async publishPlugin(req: PublishRequest): Promise<PublishTargetResult[]> {
    return tauriInvoke<PublishTargetResult[]>("publish_plugin", { req });
  },

  // ---- Plugin Submission & Admin Review Workflow ----
  async submitPluginSubmission(
    draft: PluginSubmissionDraft
  ): Promise<SubmissionSubmitResult> {
    return tauriInvoke<SubmissionSubmitResult>("submit_plugin_submission", {
      draft,
    });
  },

  async listManageableTargetIds(): Promise<string[]> {
    return tauriInvoke<string[]>("list_manageable_target_ids");
  },

  async listPendingSubmissions(
    targetIds?: string[] | null
  ): Promise<PluginSubmissionItem[]> {
    return tauriInvoke<PluginSubmissionItem[]>("list_pending_submissions", {
      targetIds: targetIds ?? null,
    });
  },

  async downloadSubmissionForReview(
    downloadUrl: string,
    expectedSha256: string | null | undefined,
    pluginId: string,
    version: string
  ): Promise<ReviewDownloadResult> {
    return tauriInvoke<ReviewDownloadResult>("download_submission_for_review", {
      downloadUrl,
      expectedSha256: expectedSha256 ?? null,
      pluginId,
      version,
    });
  },

  async approveAndMergeSubmission(
    req: ApproveSubmissionRequest
  ): Promise<PublishTargetResult[]> {
    return tauriInvoke<PublishTargetResult[]>("approve_and_merge_submission", {
      req,
    });
  },

  async rejectSubmission(req: RejectSubmissionRequest): Promise<void> {
    await tauriInvoke<void>("reject_submission", { req });
  },

  async openReviewsDir(): Promise<void> {
    await tauriInvoke<void>("open_reviews_dir");
  },
};
