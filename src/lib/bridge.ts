import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AppNotice,
  AppPaths,
  AppSettings,
  DictationEntry,
  LlmTestResult,
  NoticeCode,
  NoticeSource,
  PermissionStatus,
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
  dictationsPath: '%APPDATA%\\com.voca.desktop\\dictations.json',
  modelsDir: '%APPDATA%\\com.voca.desktop\\models\\',
  platform: typeof navigator !== 'undefined' && navigator.userAgent.includes('Mac') ? 'macos' : 'windows',
  version: '0.1.0',
};

export interface DownloadProgressPayload {
  modelId: string;
  progress: number;
  downloadedBytes: number;
  totalBytes: number;
}

export const bridge = {
  async getAppPaths(): Promise<AppPaths> {
    if (isTauriRuntime()) {
      return invoke<AppPaths>('get_app_paths');
    }
    return DEFAULT_FALLBACK_PATHS;
  },

  async loadSettings(): Promise<AppSettings | null> {
    if (isTauriRuntime()) {
      return invoke<AppSettings | null>('load_settings');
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
      await invoke('save_settings', { settings });
      return;
    }
    localStorage.setItem(STORAGE_KEYS.settings, JSON.stringify(settings));
  },

  async loadDictations(): Promise<DictationEntry[] | null> {
    if (isTauriRuntime()) {
      return invoke<DictationEntry[]>('load_dictations');
    }
    const raw = localStorage.getItem(STORAGE_KEYS.dictations);
    if (!raw) return null;
    try {
      return JSON.parse(raw) as DictationEntry[];
    } catch {
      return null;
    }
  },

  async saveDictation(entry: DictationEntry, allItems: DictationEntry[]): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('save_dictation', { entry });
      return;
    }
    localStorage.setItem(STORAGE_KEYS.dictations, JSON.stringify(allItems));
  },

  async deleteDictation(id: string, remaining: DictationEntry[]): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('delete_dictation', { id });
      return;
    }
    localStorage.setItem(STORAGE_KEYS.dictations, JSON.stringify(remaining));
  },

  async clearDictations(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('clear_dictations');
      return;
    }
    localStorage.setItem(STORAGE_KEYS.dictations, JSON.stringify([]));
  },

  async listAudioDevices(): Promise<string[]> {
    if (isTauriRuntime()) {
      return invoke<string[]>('list_audio_devices');
    }
    return ['System Default Microphone', 'Built-in Array Microphone'];
  },

  async listInstalledModels(): Promise<string[]> {
    if (isTauriRuntime()) {
      return invoke<string[]>('list_installed_models');
    }
    return [];
  },

  async listPartialModels(): Promise<string[]> {
    if (isTauriRuntime()) {
      return invoke<string[]>('list_partial_models');
    }
    return [];
  },

  async getNotices(): Promise<AppNotice[]> {
    if (isTauriRuntime()) {
      return invoke<AppNotice[]>('get_notices');
    }
    return [];
  },

  async dismissNotice(source: NoticeSource, code: NoticeCode): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('dismiss_notice', { source, code });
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
      await invoke('download_model', { modelId });
    }
  },

  async cancelModelDownload(modelId: string): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('cancel_model_download', { modelId });
    }
  },

  async deleteModelFiles(modelId: string): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('delete_model_files', { modelId });
    }
  },

  async unloadActiveModel(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('unload_active_model');
    }
  },

  async startRecording(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('start_recording');
    }
  },

  async stopAndTranscribe(): Promise<DictationEntry | null> {
    if (isTauriRuntime()) {
      return invoke<DictationEntry | null>('stop_and_transcribe');
    }
    return null;
  },

  async cancelRecording(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('cancel_recording');
    }
  },

  async playTestChime(kind: 'start' | 'stop', volume: number): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('play_test_chime', { kind, volume });
    }
  },

  async playDictationAudio(audioFile: string, volume?: number): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('play_dictation_audio', { audioFile, volume });
    }
  },

  async retryDictation(id: string): Promise<DictationEntry | null> {
    if (isTauriRuntime()) {
      return invoke<DictationEntry>('retry_dictation', { id });
    }
    return null;
  },

  async setPillState(visible: boolean, position: string): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('set_pill_state', { visible, position });
    }
  },

  async resizePillWindow(width: number, height: number): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('resize_pill_window', { width, height });
    }
  },

  async startShortcutRecording(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('start_shortcut_recording');
    }
  },

  async stopShortcutRecording(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('stop_shortcut_recording');
    }
  },

  async openDataDir(): Promise<boolean> {
    if (isTauriRuntime()) {
      await invoke('open_data_dir');
      return true;
    }
    return false;
  },

  async openModelsDir(): Promise<boolean> {
    if (isTauriRuntime()) {
      await invoke('open_models_dir');
      return true;
    }
    return false;
  },

  async openLogDir(): Promise<boolean> {
    if (isTauriRuntime()) {
      await invoke('open_log_dir');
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
      return invoke<LlmTestResult>('test_llm_connection', { endpoint, model, apiKey });
    }
    return {
      ok: false,
      latencyMs: 0,
      message: 'Connection test runs inside the Tauri desktop app.',
    };
  },

  async getPermissionStatus(): Promise<PermissionStatus> {
    if (isTauriRuntime()) {
      return invoke<PermissionStatus>('get_permission_status');
    }
    return {
      microphone: 'unknown',
      accessibility: 'notApplicable',
    };
  },

  async openAccessibilitySettings(): Promise<void> {
    if (isTauriRuntime()) {
      await invoke('open_accessibility_settings');
    }
  },

  async requestMicrophonePermission(): Promise<'granted' | 'denied' | 'unknown'> {
    if (isTauriRuntime()) {
      return invoke<'granted' | 'denied' | 'unknown'>('request_microphone_permission');
    }
    return 'unknown';
  },

  async checkForUpdates(): Promise<UpdateCheckResult> {
    if (isTauriRuntime()) {
      return invoke<UpdateCheckResult>('check_for_updates');
    }
    return {
      status: 'unconfigured',
      currentVersion: '0.1.0',
      message: 'Update check runs inside the Tauri desktop app.',
    };
  },

  async listenEvent<T>(eventName: string, handler: (payload: T) => void): Promise<UnlistenFn> {
    if (!isTauriRuntime()) {
      return () => undefined;
    }
    return listen<T>(eventName, (event) => handler(event.payload));
  },
};
