import type { LanguageCode } from '../data/languages';

export type { LanguageCode };

export type NavSection =
  | 'home'
  | 'insights'
  | 'dictionary'
  | 'models'
  | 'general'
  | 'advanced'
  | 'about';

export type DictionaryEntryKind = 'word' | 'replacement';

export interface DictionaryEntry {
  id: string;
  kind: DictionaryEntryKind;
  misspelling?: string | null;
  word: string;
  caseSensitive?: boolean;
}

export type ModelEngine = 'audio-llm' | 'whisper-ggml' | 'onnx-tdt' | 'onnx-ctc';

export type ScoreTier = 'studio' | 'strong' | 'usable' | 'limited';

export type ModelBadge = 'Recommended' | 'Faster' | 'More accurate';

export interface ModelSpec {
  id: string;
  name: string;
  description: string;
  badge?: ModelBadge;
  livePreview: boolean;
  translates: boolean;
  /** Original Voca Resonance Score (0–100) per supported language */
  scores: Partial<Record<LanguageCode, number>>;
  supportedLanguages: LanguageCode[];
  speed: 1 | 2 | 3 | 4;
  sizeLabel: string;
  sizeMb: number;
  engine: ModelEngine;
  repo?: string;
  nativeEngineReady?: boolean;
  downloadFileName?: string;
  license?: string;
  sha256?: string;
  defaultParams: {
    computeDevice: 'auto' | 'gpu' | 'cpu';
    quantization?: 'Q4_K_M' | 'Q8_0' | 'FP16';
    beamSize?: number;
    temperature?: number;
    chunkLatencyMs?: number;
    cpuThreads?: number;
    decodingStrategy?: 'greedy' | 'beam';
    itn?: boolean;
    wordTimestamps?: boolean;
    smartPunctuation?: boolean;
  };
}

export interface DictationEntry {
  id: string;
  text: string;
  createdAt: string;
  durationSec: number;
  wordCount: number;
  modelId: string;
  modelName: string;
  language: string;
  targetApp?: string;
  audioFile?: string | null;
  saved?: boolean;
}

export type NoticeCode =
  | 'noMicrophone'
  | 'micPermissionDenied'
  | 'microphoneSilent'
  | 'modelMissing'
  | 'modelLoadFailed'
  | 'transcriptionFailed'
  | 'pasteBlockedAdmin'
  | 'pasteFailed'
  | 'postProcessFailed'
  | 'shortcutConflict';

export type NoticeLevel = 'error' | 'warning';
export type NoticeSource = 'dictation' | 'model' | 'shortcut';

export interface AppNotice {
  code: NoticeCode;
  level: NoticeLevel;
  source: NoticeSource;
  message: string;
  createdAt: string;
}

export type ShortcutBehavior = 'smart' | 'hold' | 'toggle';

export type OverlayPosition =
  | 'bottom-center'
  | 'top-center'
  | 'bottom-right'
  | 'bottom-left'
  | 'near-cursor'
  | 'hidden';

export type UnloadPolicy = 'never' | '2m' | '5m' | '15m' | 'immediate';

export type PasteMethod = 'clipboard-restore' | 'direct-keys' | 'clipboard-only';

export type ThemeMode = 'obsidian' | 'pearl' | 'system';

export type LlmPromptPreset = 'clean' | 'email' | 'bullets' | 'custom';

export interface LlmTestResult {
  ok: boolean;
  latencyMs: number;
  message: string;
  sample?: string;
}

export interface PermissionStatus {
  microphone: 'granted' | 'denied' | 'unknown';
  accessibility: 'granted' | 'denied' | 'notApplicable';
}

export interface UpdateCheckResult {
  status: 'upToDate' | 'available' | 'unconfigured' | 'error';
  currentVersion: string;
  latestVersion?: string;
  notes?: string;
  message: string;
}

export type PipelineState = 'idle' | 'listening' | 'transcribing' | 'ready';

export interface StreamTextPayload {
  committed: string;
  tentative: string;
}

export interface ModelConfig {
  computeDevice: 'auto' | 'gpu' | 'cpu';
  inputLanguage: 'auto' | LanguageCode;
  translateToEnglish: boolean;
  livePreviewEnabled: boolean;
  chunkLatencyMs: number;
  // audio-llm
  quantization: 'Q4_K_M' | 'Q8_0' | 'FP16';
  smartPunctuation: boolean;
  stylePrompt: string;
  // whisper-ggml
  beamSize: number;
  temperature: number;
  initialPrompt: string;
  vadFilter: boolean;
  // onnx-tdt / onnx-ctc
  decodingStrategy: 'greedy' | 'beam';
  itn: boolean;
  wordTimestamps: boolean;
  cpuThreads: number;
}

export interface AppSettings {
  selectedModelId: string;
  selectedLanguages: LanguageCode[];
  general: {
    transcribeShortcut: string;
    shortcutBehavior: ShortcutBehavior;
    cancelShortcut: string;
    cancelOnShortcut: boolean;
    cancelOnShortTap: boolean;
    cancelOnFocusChange: boolean;
    customWords: string[];
  };
  dictionary: DictionaryEntry[];
  modelConfigs: Record<string, ModelConfig>;
  advanced: {
    startHidden: boolean;
    launchOnStartup: boolean;
    showTray: boolean;
    overlayPosition: OverlayPosition;
    unloadModelPolicy: UnloadPolicy;
    micDevice: string;
    pasteMethod: PasteMethod;
    vadThreshold: number;
    modelsDirectory: string;
    audioFeedbackEnabled: boolean;
    audioFeedbackVolume: number;
    muteWhileRecording: boolean;
    llmPolishEnabled?: boolean;
    llmEndpoint?: string | null;
    llmModel?: string | null;
    llmApiKey?: string | null;
    llmPromptPreset?: LlmPromptPreset;
    llmCustomPrompt?: string;
    experimental: {
      contextAwareFormatting: boolean;
      fillerWordRemoval: boolean;
      multiSpeakerDiarization: boolean;
      localLlmPolish: boolean;
    };
  };
  appearance: {
    theme: ThemeMode;
    appLanguage: string;
  };
}

export interface AppPaths {
  dataDir: string;
  settingsPath: string;
  dictationsPath: string;
  modelsDir: string;
  platform: string;
  version: string;
}
