import type {
  AppNotice as BindingsAppNotice,
  AppPaths as BindingsAppPaths,
  CatalogModel as BindingsCatalogModel,
  CatalogRoot as BindingsCatalogRoot,
  DeviceInfo as BindingsDeviceInfo,
  LlmTestResult as BindingsLlmTestResult,
  NoticeCode as BindingsNoticeCode,
  NoticeLevel as BindingsNoticeLevel,
  NoticeSource as BindingsNoticeSource,
  PermissionStatus as BindingsPermissionStatus,
  StreamTextEvent,
  UpdateCheckResult as BindingsUpdateCheckResult,
} from '../bindings';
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
  misspelling: string | null;
  word: string;
  caseSensitive: boolean;
}

export type ModelEngine = 'audio-llm' | 'whisper-ggml' | 'onnx-tdt' | 'onnx-ctc';

export type ScoreTier = 'studio' | 'strong' | 'usable' | 'limited';

export type CatalogModel = BindingsCatalogModel;
export type CatalogRoot = BindingsCatalogRoot;
export type DeviceInfo = BindingsDeviceInfo;

export interface ModelSpec {
  id: string;
  name: string;
  description: string;
  livePreview: boolean;
  translates: boolean;
  /** Original Voca Resonance Score (0–100) per supported language */
  scores: Partial<Record<LanguageCode, number>>;
  benchmarks: {
    accuracy: number;
    speed: number;
    multilingual: number;
    efficiency: number;
  };
  capabilities: {
    streaming: boolean;
    translate: boolean;
    languageDetection: boolean;
  };
  supportedLanguages: LanguageCode[];
  speed: 1 | 2 | 3 | 4;
  sizeLabel: string;
  sizeMb: number;
  engine: ModelEngine;
  repo: string;
  nativeEngineReady: boolean;
  downloadFileName?: string;
  license: string;
  sha256?: string;
  files: { name: string; url: string; sha256?: string | null }[];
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
  targetApp?: string | null;
  audioFile?: string | null;
  saved?: boolean;
}

export type NoticeCode = BindingsNoticeCode;
export type NoticeLevel = BindingsNoticeLevel;
export type NoticeSource = BindingsNoticeSource;
export type AppNotice = BindingsAppNotice;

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

export type LlmTestResult = BindingsLlmTestResult;
export type PermissionStatus = BindingsPermissionStatus;
export type UpdateCheckResult = BindingsUpdateCheckResult;
export type AppPaths = BindingsAppPaths;

export type PipelineState = 'idle' | 'listening' | 'transcribing' | 'ready';

export type StreamTextPayload = StreamTextEvent;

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
  onboardingCompleted: boolean;
  onboardingStep: number;
  onboardingVersion: number;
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
    llmPolishEnabled: boolean;
    llmEndpoint: string | null;
    llmModel: string | null;
    llmApiKey: string | null;
    llmPromptPreset: LlmPromptPreset;
    llmCustomPrompt: string;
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
