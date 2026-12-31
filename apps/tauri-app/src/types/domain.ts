export interface AppSettings {
  dataRoot: string;
  mirrorMode: "cn" | "official";
  httpProxy: string;
  autoBackupEnv: boolean;
  closeBehavior: string;
  cacheSizeMb: number;
}

export interface PluginActionDef {
  id: string;
  name: string;
  description: string;
  inputPlaceholder?: string | null;
}

export interface PluginUiSpec {
  entry: string;
  mode?: "sandbox_iframe" | string;
}

export interface PluginSettingOption {
  label: string;
  value: string;
}

export interface PluginSettingField {
  key: string;
  label: string;
  type:
    | "string"
    | "number"
    | "boolean"
    | "select"
    | "textarea"
    | "password"
    | string;
  description?: string | null;
  placeholder?: string | null;
  default?: unknown;
  options?: PluginSettingOption[];
  min?: number | null;
  max?: number | null;
}

export interface PluginRecord {
  manifestVersion?: number;
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  kind: "ui_tool" | "rpc_tool" | "hybrid" | string;
  category: string;
  builtin: boolean;
  enabled: boolean;
  icon?: string | null;
  order?: number;
  navLabel?: string | null;
  ui?: PluginUiSpec | null;
  platforms?: string[];
  supportedOnCurrentOs?: boolean;
  currentOs?: string;
  tags?: string[];
  permissions: string[];
  entryCommand?: string[] | null;
  entryCommands?: Record<string, string[]> | null;
  persistent?: boolean;
  actions: PluginActionDef[];
  settingsSchema?: PluginSettingField[];
  pluginDir?: string | null;
  openSource?: boolean | null;
  distribution?: "precompiled" | "source" | "ui_only" | string | null;
  homepage?: string | null;
}

export interface PluginInvokeResult {
  ok: boolean;
  output: string;
  durationMs: number;
  stderr?: string | null;
}

export interface MarketSource {
  id: string;
  name: string;
  url: string;
  enabled: boolean;
}

export interface MarketPluginItem {
  id: string;
  name: string;
  version: string;
  description: string;
  author: string;
  category: string;
  icon?: string | null;
  kind: string;
  platforms: string[];
  tags: string[];
  openSource: boolean;
  distribution?: string | null;
  homepage?: string | null;
  changelog?: string | null;
  downloads: Record<string, string>;
  checksums?: Record<string, string>;
  resolvedDownloadUrl?: string | null;
  resolvedSha256?: string | null;
  sourceName: string;
  installedVersion?: string | null;
  hasUpdate: boolean;
  supportedOnCurrentOs: boolean;
}

export interface MarketFetchResult {
  sourcesChecked: number;
  plugins: MarketPluginItem[];
  errors: string[];
}

export interface PluginPackageResult {
  outputPath: string;
  sizeBytes: number;
  pluginId: string;
  version: string;
  sha256?: string | null;
}

export interface PublisherTarget {
  id: string;
  name: string;
  provider: "github" | "gitee" | string;
  owner: string;
  repo: string;
  branch: string;
  token: string;
  releaseTagPrefix: string;
  registryPath: string;
  enabled: boolean;
}

export interface PublisherConfig {
  targets: PublisherTarget[];
}

export interface PublishRequest {
  pluginId: string;
  targetIds: string[];
  changelog?: string | null;
  createRelease: boolean;
  universalPlatform: boolean;
}

export interface PublishTargetResult {
  targetId: string;
  targetName: string;
  provider: string;
  ok: boolean;
  message: string;
  releaseUrl?: string | null;
  downloadUrl?: string | null;
  registryRawUrl?: string | null;
  sha256?: string | null;
}
