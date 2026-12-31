export interface AppSettings {
  dataRoot: string;
  httpProxy: string;
  closeBehavior: string;
  cacheSizeMb: number;
}

export interface AppUpdateAsset {
  name: string;
  downloadUrl: string;
  sizeBytes: number;
}

export interface AppUpdateCheckResult {
  currentVersion: string;
  latestVersion?: string | null;
  hasUpdate: boolean;
  source?: string | null;
  releaseUrl?: string | null;
  releaseNotes?: string | null;
  assets: AppUpdateAsset[];
  error?: string | null;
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
  autoStart?: boolean;
  actions: PluginActionDef[];
  settingsSchema?: PluginSettingField[];
  pluginDir?: string | null;
  openSource?: boolean | null;
  distribution?: "precompiled" | "source" | "ui_only" | string | null;
  homepage?: string | null;
  repoUrl?: string | null;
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
  repoUrl?: string | null;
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
  platforms?: Array<"windows" | "macos" | "linux">;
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

export interface PluginSubmissionDraft {
  pluginId: string;
  provider: "github" | "gitee" | string;
  owner: string;
  repo: string;
  downloadUrl: string;
  changelog: string;
  universalPlatform: boolean;
  token?: string | null;
}

export interface SubmissionSubmitResult {
  mode: "api_created" | "browser_prefill" | string;
  issueUrl: string;
  title: string;
  body: string;
  packagePath: string;
  sha256: string;
  platform: string;
}

export interface PluginSubmissionItem {
  sourceTargetId: string;
  sourceTargetName: string;
  provider: string;
  owner: string;
  repo: string;
  issueNumber: number;
  issueUrl: string;
  title: string;
  issueAuthor: string;
  createdAt: string;
  pluginId: string;
  pluginName: string;
  version: string;
  description: string;
  author: string;
  category: string;
  icon?: string | null;
  kind: string;
  platform: string;
  downloadUrl: string;
  sha256?: string | null;
  changelog: string;
  openSource: boolean;
  distribution: string;
  repoUrl?: string | null;
}

export interface ReviewDownloadResult {
  filePath: string;
  sizeBytes: number;
  sha256: string;
  sha256Matched: boolean;
}

export interface ApproveSubmissionRequest {
  submissionTargetId: string;
  issueNumber: number;
  publishTargetIds: string[];
  downloadUrl: string;
  expectedSha256?: string | null;
  pluginId: string;
  pluginName: string;
  version: string;
  description: string;
  author: string;
  category: string;
  icon?: string | null;
  kind: string;
  platform: string;
  changelog: string;
  openSource: boolean;
  distribution: string;
  repoUrl?: string | null;
}

export interface RejectSubmissionRequest {
  submissionTargetId: string;
  issueNumber: number;
  reason: string;
}
