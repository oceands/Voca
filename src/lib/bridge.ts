import { type UnlistenFn } from '@tauri-apps/api/event';
import {
  commands,
  events,
  type AppSettings as BindingsAppSettings,
  type DictationEntry as BindingsDictationEntry,
  type DownloadProgressEvent,
  type Result,
  type ShortcutKeyMonitorEvent,
} from '../bindings';
import { FALLBACK_CATALOG_ROOT } from '../data/modelsCatalog';
import type {
  AppNotice,
  AppPaths,
  AppSettings,
  CatalogRoot,
  DeviceInfo,
  DictationEntry,
  DictionaryEntry,
  LlmTestResult,
  ModelConfig,
  NoticeCode,
  NoticeSource,
  PermissionStatus,
  PipelineState,
  StreamTextPayload,
  ThemeMode,
  UpdateCheckResult,
} from '../types/voca';

const STORAGE_KEYS = {
  settings: 'voca.v1.settings',
  dictations: 'voca.v1.dictations',
  installedModels: 'voca.v1.installedModels',
};

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const DEFAULT_FALLBACK_PATHS: AppPaths = {
  dataDir: '%APPDATA%\\com.voca.desktop\\',
  settingsPath: '%APPDATA%\\com.voca.desktop\\settings.json',
  dictationsPath: '%APPDATA%\\com.voca.desktop\\voca.db',
  modelsDir: '%APPDATA%\\com.voca.desktop\\models\\',
  platform:
    typeof navigator !== 'undefined' && navigator.userAgent.includes('Mac')
      ? 'macos'
      : 'windows',
  version: '0.1.0',
};

export type DownloadProgressPayload = DownloadProgressEvent;

function unwrap<T>(res: Result<T, string>): T {
  if (res.status === 'ok') {
    return res.data;
  }
  throw new Error(res.error);
}

function toBindingsDictation(entry: DictationEntry): BindingsDictationEntry {
  return {
    id: entry.id,
    text: entry.text,
    createdAt: entry.createdAt,
    durationSec: entry.durationSec,
    wordCount: entry.wordCount,
    modelId: entry.modelId,
    modelName: entry.modelName,
    language: entry.language,
    targetApp: entry.targetApp ?? null,
    audioFile: entry.audioFile ?? null,
    saved: entry.saved ?? false,
  };
}

function fromBindingsSettings(raw: BindingsAppSettings): AppSettings {
  return raw as unknown as AppSettings;
}

function fromBindingsDictation(raw: BindingsDictationEntry): DictationEntry {
  return raw as DictationEntry;
}

export const bridge = {
  async getAppPaths(): Promise<AppPaths> {
    if (isTauriRuntime()) {
      return commands.getAppPaths();
    }
    return DEFAULT_FALLBACK_PATHS;
  },

  async getModelCatalog(): Promise<CatalogRoot> {
    if (isTauriRuntime()) {
      return commands.getModelCatalog();
    }
    return FALLBACK_CATALOG_ROOT;
  },

  async probeComputeDevices(): Promise<DeviceInfo[]> {
    if (isTauriRuntime()) {
      return unwrap(await commands.probeComputeDevices());
    }
    return [];
  },

  async loadSettings(): Promise<AppSettings | null> {
    if (isTauriRuntime()) {
      const res = unwrap(await commands.loadSettings());
      return res ? fromBindingsSettings(res) : null;
    }
    const raw = localStorage.getItem(STORAGE_KEYS.settings);
    if (!raw) return null;
    try {
      return JSON.parse(raw) as AppSettings;
    } catch {
      return null;
    }
  },

  async saveSettings(settings: AppSettings): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.saveSettings(settings as unknown as BindingsAppSettings));
      return;
    }
    localStorage.setItem(STORAGE_KEYS.settings, JSON.stringify(settings));
  },

  async updateDictionary(
    entries: DictionaryEntry[],
    fallbackSettings?: AppSettings
  ): Promise<AppSettings | null> {
    if (isTauriRuntime()) {
      const updated = unwrap(await commands.updateDictionary(entries));
      return fromBindingsSettings(updated);
    }
    if (fallbackSettings) {
      localStorage.setItem(STORAGE_KEYS.settings, JSON.stringify(fallbackSettings));
      return fallbackSettings;
    }
    return null;
  },

  async updateModelConfig(
    modelId: string,
    config: ModelConfig,
    fallbackSettings?: AppSettings
  ): Promise<AppSettings | null> {
    if (isTauriRuntime()) {
      const updated = unwrap(await commands.updateModelConfig(modelId, config));
      return fromBindingsSettings(updated);
    }
    if (fallbackSettings) {
      localStorage.setItem(STORAGE_KEYS.settings, JSON.stringify(fallbackSettings));
      return fallbackSettings;
    }
    return null;
  },

  async setSelectedModel(
    modelId: string,
    fallbackSettings?: AppSettings
  ): Promise<AppSettings | null> {
    if (isTauriRuntime()) {
      const updated = unwrap(await commands.setSelectedModel(modelId));
      return fromBindingsSettings(updated);
    }
    if (fallbackSettings) {
      localStorage.setItem(STORAGE_KEYS.settings, JSON.stringify(fallbackSettings));
      return fallbackSettings;
    }
    return null;
  },

  async loadDictations(
    limit: number | null = null,
    offset: number | null = null
  ): Promise<DictationEntry[] | null> {
    if (isTauriRuntime()) {
      const list = unwrap(await commands.loadDictations(limit, offset));
      return list.map(fromBindingsDictation);
    }
    const raw = localStorage.getItem(STORAGE_KEYS.dictations);
    if (!raw) return null;
    try {
      const parsed = JSON.parse(raw) as DictationEntry[];
      const start = offset ?? 0;
      const end = limit !== null ? start + limit : undefined;
      return parsed.slice(start, end);
    } catch {
      return null;
    }
  },

  async saveDictation(entry: DictationEntry, allItems: DictationEntry[]): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.saveDictation(toBindingsDictation(entry)));
      return;
    }
    localStorage.setItem(STORAGE_KEYS.dictations, JSON.stringify(allItems));
  },

  async deleteDictation(id: string, remaining: DictationEntry[]): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.deleteDictation(id));
      return;
    }
    localStorage.setItem(STORAGE_KEYS.dictations, JSON.stringify(remaining));
  },

  async clearDictations(): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.clearDictations());
      return;
    }
    localStorage.setItem(STORAGE_KEYS.dictations, JSON.stringify([]));
  },

  async listAudioDevices(): Promise<string[]> {
    if (isTauriRuntime()) {
      return commands.listAudioDevices();
    }
    return ['System Default Microphone', 'Built-in Array Microphone'];
  },

  async listInstalledModels(): Promise<string[]> {
    if (isTauriRuntime()) {
      return unwrap(await commands.listInstalledModels());
    }
    return [];
  },

  async listPartialModels(): Promise<string[]> {
    if (isTauriRuntime()) {
      return unwrap(await commands.listPartialModels());
    }
    return [];
  },

  async getNotices(): Promise<AppNotice[]> {
    if (isTauriRuntime()) {
      return commands.getNotices();
    }
    return [];
  },

  async dismissNotice(source: NoticeSource, code: NoticeCode): Promise<void> {
    if (isTauriRuntime()) {
      await commands.dismissNotice(source, code);
    }
  },

  loadInstalledModelsLocal(): string[] | null {
    const raw = localStorage.getItem(STORAGE_KEYS.installedModels);
    if (!raw) return null;
    try {
      return JSON.parse(raw) as string[];
    } catch {
      return null;
    }
  },

  saveInstalledModelsLocal(ids: string[]): void {
    localStorage.setItem(STORAGE_KEYS.installedModels, JSON.stringify(ids));
  },

  async downloadModel(modelId: string): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.downloadModel(modelId));
    }
  },

  async cancelModelDownload(modelId: string): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.cancelModelDownload(modelId));
    }
  },

  async deleteModelFiles(modelId: string): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.deleteModelFiles(modelId));
    }
  },

  async unloadActiveModel(): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.unloadActiveModel());
    }
  },

  async startRecording(): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.startRecording());
    }
  },

  async stopAndTranscribe(): Promise<DictationEntry | null> {
    if (isTauriRuntime()) {
      const res = unwrap(await commands.stopAndTranscribe());
      return res ? fromBindingsDictation(res) : null;
    }
    return null;
  },

  async cancelRecording(): Promise<void> {
    if (isTauriRuntime()) {
      await commands.cancelRecording();
    }
  },

  async playTestChime(kind: 'start' | 'stop', volume: number): Promise<void> {
    if (isTauriRuntime()) {
      await commands.playTestChime(kind, volume);
    }
  },

  async startMicMonitor(device?: string | null): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.startMicMonitor(device ?? null));
    }
  },

  async stopMicMonitor(): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.stopMicMonitor());
    }
  },

  async setShortcutDictationEnabled(enabled: boolean): Promise<void> {
    if (isTauriRuntime()) {
      await commands.setShortcutDictationEnabled(enabled);
    }
  },

  async setShortcutKeyMonitor(enabled: boolean): Promise<void> {
    if (isTauriRuntime()) {
      await commands.setShortcutKeyMonitor(enabled);
    }
  },

  async playDictationAudio(audioFile: string, volume?: number): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.playDictationAudio(audioFile, volume ?? null));
    }
  },

  async retryDictation(id: string): Promise<DictationEntry | null> {
    if (isTauriRuntime()) {
      return fromBindingsDictation(unwrap(await commands.retryDictation(id)));
    }
    return null;
  },

  async setPillState(visible: boolean, position: string): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.setPillState(visible, position));
    }
  },

  async resizePillWindow(width: number, height: number): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.resizePillWindow(width, height));
    }
  },

  async startShortcutRecording(): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.startShortcutRecording());
    }
  },

  async stopShortcutRecording(): Promise<void> {
    if (isTauriRuntime()) {
      await commands.stopShortcutRecording();
    }
  },

  async openDataDir(): Promise<boolean> {
    if (isTauriRuntime()) {
      unwrap(await commands.openDataDir());
      return true;
    }
    return false;
  },

  async openModelsDir(): Promise<boolean> {
    if (isTauriRuntime()) {
      unwrap(await commands.openModelsDir());
      return true;
    }
    return false;
  },

  async openLogDir(): Promise<boolean> {
    if (isTauriRuntime()) {
      unwrap(await commands.openLogDir());
      return true;
    }
    return false;
  },

  async testLlmConnection(
    endpoint: string,
    model: string,
    apiKey: string
  ): Promise<LlmTestResult> {
    if (isTauriRuntime()) {
      return commands.testLlmConnection(endpoint, model, apiKey);
    }
    return {
      ok: false,
      latencyMs: 0,
      message: 'Connection test runs inside the Tauri desktop app.',
      sample: null,
    };
  },

  async getPermissionStatus(): Promise<PermissionStatus> {
    if (isTauriRuntime()) {
      return commands.getPermissionStatus();
    }
    return {
      microphone: 'unknown',
      accessibility: 'notApplicable',
    };
  },

  async openAccessibilitySettings(): Promise<void> {
    if (isTauriRuntime()) {
      unwrap(await commands.openAccessibilitySettings());
    }
  },

  async requestMicrophonePermission(): Promise<'granted' | 'denied' | 'unknown'> {
    if (isTauriRuntime()) {
      const status = unwrap(await commands.requestMicrophonePermission());
      if (status === 'granted' || status === 'denied') return status;
      return 'unknown';
    }
    return 'unknown';
  },

  async checkForUpdates(): Promise<UpdateCheckResult> {
    if (isTauriRuntime()) {
      return commands.checkForUpdates();
    }
    return {
      status: 'unconfigured',
      currentVersion: '1.0.1',
      latestVersion: null,
      notes: null,
      message: 'Update check runs inside the Tauri desktop app.',
    };
  },

  async installUpdate(): Promise<UpdateCheckResult> {
    if (isTauriRuntime()) {
      return commands.installUpdate();
    }
    return {
      status: 'unconfigured',
      currentVersion: '1.0.1',
      latestVersion: null,
      notes: null,
      message: 'Installing updates runs inside the Voca desktop app.',
    };
  },

  onPipelineState(handler: (state: PipelineState) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.pipelineStateEvent.listen((ev) => handler(ev.payload as PipelineState));
  },

  onPipelineError(handler: (err: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.pipelineErrorEvent.listen((ev) => handler(ev.payload));
  },

  onAudioLevels(handler: (levels: number[]) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.audioLevelsEvent.listen((ev) => handler(ev.payload));
  },

  onStreamText(handler: (payload: StreamTextPayload) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.streamTextEvent.listen((ev) => handler(ev.payload));
  },

  onDictationCompleted(handler: (entry: DictationEntry) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.dictationCompletedEvent.listen((ev) =>
      handler(fromBindingsDictation(ev.payload))
    );
  },

  onDownloadProgress(handler: (payload: DownloadProgressPayload) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.downloadProgressEvent.listen((ev) => handler(ev.payload));
  },

  onNoticesUpdated(handler: (notices: AppNotice[]) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.noticesUpdatedEvent.listen((ev) => handler(ev.payload));
  },

  onThemeChanged(handler: (theme: ThemeMode) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.themeChangedEvent.listen((ev) => handler(ev.payload as ThemeMode));
  },

  onSettingsChanged(handler: (settings: AppSettings) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.settingsChangedEvent.listen((ev) => handler(fromBindingsSettings(ev.payload)));
  },

  onModelUnloaded(handler: (modelId: string | null) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.modelUnloadedEvent.listen((ev) => handler(ev.payload));
  },

  onShortcutRecordingPreview(handler: (combo: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.shortcutRecordingPreviewEvent.listen((ev) => handler(ev.payload));
  },

  onShortcutRecorded(handler: (combo: string) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.shortcutRecordedEvent.listen((ev) => handler(ev.payload));
  },

  onShortcutKeyMonitor(handler: (payload: ShortcutKeyMonitorEvent) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) return Promise.resolve(() => undefined);
    return events.shortcutKeyMonitorEvent.listen((ev) => handler(ev.payload));
  },
};
