import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { normalizeLanguageCode } from '../data/languages';
import { MODELS_CATALOG } from '../data/modelsCatalog';
import { bridge, isTauriRuntime, type DownloadProgressPayload } from '../lib/bridge';
import { computeInsights, type VocaInsights } from '../lib/insights';
import { useVoiceRecorder } from '../lib/useVoiceRecorder';
import type {
  AppNotice,
  AppPaths,
  AppSettings,
  DictationEntry,
  DictionaryEntry,
  LanguageCode,
  ModelConfig,
  ModelSpec,
  NavSection,
  NoticeCode,
  NoticeSource,
  PipelineState,
  ShortcutBehavior,
  StreamTextPayload,
} from '../types/voca';

export function buildDefaultModelConfig(model: ModelSpec): ModelConfig {
  return {
    computeDevice: model.defaultParams.computeDevice ?? 'auto',
    inputLanguage: 'auto',
    translateToEnglish: false,
    livePreviewEnabled: model.livePreview,
    chunkLatencyMs: model.defaultParams.chunkLatencyMs ?? 240,
    quantization: model.defaultParams.quantization ?? 'Q4_K_M',
    smartPunctuation: model.defaultParams.smartPunctuation ?? true,
    stylePrompt: '',
    beamSize: model.defaultParams.beamSize ?? 2,
    temperature: model.defaultParams.temperature ?? 0.0,
    initialPrompt: '',
    vadFilter: true,
    decodingStrategy: model.defaultParams.decodingStrategy ?? 'greedy',
    itn: model.defaultParams.itn ?? true,
    wordTimestamps: model.defaultParams.wordTimestamps ?? false,
    cpuThreads: model.defaultParams.cpuThreads ?? 4,
  };
}

const DEFAULT_SETTINGS: AppSettings = {
  selectedModelId: 'whisper-small',
  selectedLanguages: ['en', 'hi'],
  general: {
    transcribeShortcut: 'Ctrl+Shift+Space',
    shortcutBehavior: 'smart',
    cancelShortcut: 'Escape',
    cancelOnShortcut: true,
    cancelOnShortTap: true,
    cancelOnFocusChange: false,
    customWords: [],
  },
  dictionary: [],
  modelConfigs: {},
  advanced: {
    startHidden: false,
    launchOnStartup: false,
    showTray: true,
    overlayPosition: 'bottom-center',
    unloadModelPolicy: '5m',
    micDevice: 'System Default Microphone',
    pasteMethod: 'clipboard-restore',
    vadThreshold: 0.45,
    modelsDirectory: '%APPDATA%\\com.voca.desktop\\models\\',
    audioFeedbackEnabled: true,
    audioFeedbackVolume: 0.7,
    muteWhileRecording: false,
    llmPolishEnabled: false,
    llmEndpoint: 'https://api.groq.com/openai/v1',
    llmModel: 'llama-3.3-70b-versatile',
    llmApiKey: '',
    llmPromptPreset: 'clean',
    llmCustomPrompt: '',
    experimental: {
      contextAwareFormatting: true,
      fillerWordRemoval: true,
      multiSpeakerDiarization: false,
      localLlmPolish: false,
    },
  },
  appearance: {
    theme: 'obsidian',
    appLanguage: 'English',
  },
};

function daysAgoIso(daysAgo: number, hour: number, minute: number): string {
  const dt = new Date();
  dt.setDate(dt.getDate() - daysAgo);
  dt.setHours(hour, minute, 0, 0);
  return dt.toISOString();
}

const SEED_DICTATIONS: DictationEntry[] = [
  {
    id: 'dict-seed-1',
    text: 'Ship V1 of Voca with the left navigation bar, our own per-language model scoring, and a dedicated Insights page tracking words per minute and streaks.',
    createdAt: daysAgoIso(0, 10, 42),
    durationSec: 10.4,
    wordCount: 26,
    modelId: 'whisper-small',
    modelName: 'Whisper Small',
    language: 'en',
    targetApp: 'VS Code',
  },
  {
    id: 'dict-seed-2',
    text: 'Aaj ki product sync mein hum Silero VAD aur local Whisper latency ko test karenge.',
    createdAt: daysAgoIso(0, 9, 15),
    durationSec: 6.1,
    wordCount: 14,
    modelId: 'whisper-small',
    modelName: 'Whisper Small',
    language: 'hi',
    targetApp: 'Slack',
  },
  {
    id: 'dict-seed-3',
    text: 'Download Whisper Large v3 Turbo from the Models tab and hold the global shortcut to dictate directly into Notion.',
    createdAt: daysAgoIso(1, 17, 20),
    durationSec: 8.2,
    wordCount: 20,
    modelId: 'whisper-large-v3-turbo',
    modelName: 'Whisper Large v3 Turbo',
    language: 'en',
    targetApp: 'Notion',
  },
  {
    id: 'dict-seed-4',
    text: 'Reminder to verify that unloading idle models after five minutes frees GPU memory cleanly on Windows laptops.',
    createdAt: daysAgoIso(1, 11, 5),
    durationSec: 7.4,
    wordCount: 18,
    modelId: 'whisper-small',
    modelName: 'Whisper Small',
    language: 'en',
    targetApp: 'Linear',
  },
  {
    id: 'dict-seed-5',
    text: 'All model weights, shortcut preferences, and dictation logs live locally on disk with zero forced cloud telemetry.',
    createdAt: daysAgoIso(2, 15, 30),
    durationSec: 7.2,
    wordCount: 18,
    modelId: 'whisper-small',
    modelName: 'Whisper Small',
    language: 'en',
    targetApp: 'Obsidian',
  },
  {
    id: 'dict-seed-6',
    text: 'Kal subah design team ke saath Acoustic Blossom pill animation aur light theme contrast final karna hai.',
    createdAt: daysAgoIso(3, 14, 10),
    durationSec: 7.1,
    wordCount: 17,
    modelId: 'whisper-small',
    modelName: 'Whisper Small',
    language: 'hi',
    targetApp: 'Slack',
  },
];

interface VocaContextValue {
  activeNav: NavSection;
  setActiveNav: (nav: NavSection) => void;
  settings: AppSettings;
  updateSettings: (updater: (prev: AppSettings) => AppSettings) => void;
  dictations: DictationEntry[];
  insights: VocaInsights;
  deleteDictation: (id: string) => void;
  clearDictations: () => void;
  retryingId: string | null;
  retryDictation: (id: string) => void;
  playDictationAudio: (audioFile: string) => void;
  installedModelIds: string[];
  partialModelIds: string[];
  downloadingModels: Record<string, number>;
  downloadModel: (modelId: string) => void;
  cancelDownload: (modelId: string) => void;
  deleteModel: (modelId: string) => void;
  selectModel: (modelId: string) => void;
  activeModel: ModelSpec;
  activeModelConfig: ModelConfig;
  updateActiveModelConfig: (patch: Partial<ModelConfig>) => void;
  toggleSelectedLanguage: (code: LanguageCode) => void;
  setSelectedLanguages: (langs: LanguageCode[]) => void;
  audioDevices: string[];
  modelLoadedInMemory: boolean;
  unloadModelNow: () => void;
  appPaths: AppPaths | null;
  pipelineState: PipelineState;
  liveTranscript: string;
  audioLevels: number[];
  isPillVisible: boolean;
  startDictation: () => void;
  stopDictation: () => void;
  cancelDictation: () => void;
  toggleDictation: () => void;
  triggerOverlayTest: () => void;
  notices: AppNotice[];
  dismissNotice: (source: NoticeSource, code: NoticeCode) => void;
  toastMessage: string | null;
  showToast: (msg: string) => void;
}

const VocaContext = createContext<VocaContextValue | null>(null);

function matchesShortcut(e: KeyboardEvent, shortcutStr: string): boolean {
  const parts = shortcutStr
    .split('+')
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);
  if (parts.length === 0) return false;

  const needCtrl = parts.includes('ctrl') || parts.includes('control');
  const needShift = parts.includes('shift');
  const needAlt = parts.includes('alt') || parts.includes('option');
  const needMeta = parts.includes('cmd') || parts.includes('meta') || parts.includes('super');

  if (e.ctrlKey !== needCtrl) return false;
  if (e.shiftKey !== needShift) return false;
  if (e.altKey !== needAlt) return false;
  if (e.metaKey !== needMeta) return false;

  const keyToken = parts[parts.length - 1];
  const pressed = e.code === 'Space' ? 'space' : e.key.toLowerCase();
  return pressed === keyToken;
}

export const VocaProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const isNative = isTauriRuntime();
  const [activeNav, setActiveNav] = useState<NavSection>('home');
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [dictations, setDictations] = useState<DictationEntry[]>(isNative ? [] : SEED_DICTATIONS);
  const [installedModelIds, setInstalledModelIds] = useState<string[]>(
    isNative ? [] : ['whisper-small', 'qwen3-asr-0.6b']
  );
  const [partialModelIds, setPartialModelIds] = useState<string[]>([]);
  const [downloadingModels, setDownloadingModels] = useState<Record<string, number>>({});
  const [notices, setNotices] = useState<AppNotice[]>([]);
  const [retryingId, setRetryingId] = useState<string | null>(null);
  const [audioDevices, setAudioDevices] = useState<string[]>(['System Default Microphone']);
  const [modelLoadedInMemory, setModelLoadedInMemory] = useState<boolean>(!isNative);
  const [appPaths, setAppPaths] = useState<AppPaths | null>(null);
  const [testPillActive, setTestPillActive] = useState<boolean>(false);
  const [toastMessage, setToastMessage] = useState<string | null>(null);

  // Native Rust pipeline state (used when running inside Tauri)
  const [nativePipelineState, setNativePipelineState] = useState<PipelineState>('idle');
  const [nativeLiveTranscript, setNativeLiveTranscript] = useState<string>('');
  const [nativeAudioLevels, setNativeAudioLevels] = useState<number[]>(Array(9).fill(0.15));

  const toastTimerRef = useRef<number | null>(null);
  const testTimerRef = useRef<number | null>(null);
  const pressStartRef = useRef<number>(0);
  const toggledSmartRef = useRef<boolean>(false);

  const showToast = useCallback((msg: string) => {
    setToastMessage(msg);
    if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => setToastMessage(null), 3200);
  }, []);

  // Initial load from Tauri or localStorage
  useEffect(() => {
    let mounted = true;
    (async () => {
      const [paths, savedSettings, savedDictations, devices] = await Promise.all([
        bridge.getAppPaths(),
        bridge.loadSettings(),
        bridge.loadDictations(),
        bridge.listAudioDevices(),
      ]);
      if (!mounted) return;
      setAppPaths(paths);
      setAudioDevices(devices);

      if (savedSettings) {
        const normalizedLangs = (savedSettings.selectedLanguages ?? [])
          .map((l) => normalizeLanguageCode(String(l)))
          .filter((l): l is LanguageCode => l !== null);

        const normalizedModelConfigs: Record<string, ModelConfig> = {};
        for (const [mId, cfg] of Object.entries(savedSettings.modelConfigs ?? {})) {
          const normInput =
            cfg.inputLanguage === 'auto'
              ? 'auto'
              : normalizeLanguageCode(String(cfg.inputLanguage)) ?? 'auto';
          normalizedModelConfigs[mId] = { ...cfg, inputLanguage: normInput };
        }

        const rawBehavior = savedSettings.general?.shortcutBehavior as string | undefined;
        const normalizedBehavior: ShortcutBehavior =
          rawBehavior === 'hold' || rawBehavior === 'toggle' || rawBehavior === 'smart'
            ? rawBehavior
            : 'smart';

        let hydratedDictionary: DictionaryEntry[] = savedSettings.dictionary ?? [];
        let hydratedLegacyWords = savedSettings.general?.customWords ?? [];
        if (hydratedDictionary.length === 0 && hydratedLegacyWords.length > 0) {
          const seen = new Set<string>();
          hydratedDictionary = [];
          for (const rawWord of hydratedLegacyWords) {
            const trimmed = rawWord.trim();
            if (!trimmed) continue;
            const lower = trimmed.toLowerCase();
            if (seen.has(lower)) continue;
            seen.add(lower);
            hydratedDictionary.push({
              id: `dict-word-${lower}-${hydratedDictionary.length}`,
              kind: 'word',
              misspelling: null,
              word: trimmed,
              caseSensitive: false,
            });
          }
          hydratedLegacyWords = [];
        }

        setSettings((prev) => ({
          ...prev,
          ...savedSettings,
          selectedLanguages: normalizedLangs.length > 0 ? normalizedLangs : prev.selectedLanguages,
          general: {
            ...prev.general,
            ...(savedSettings.general ?? {}),
            customWords: hydratedLegacyWords,
            shortcutBehavior: normalizedBehavior,
          },
          dictionary: hydratedDictionary,
          advanced: {
            ...prev.advanced,
            ...(savedSettings.advanced ?? {}),
            modelsDirectory: savedSettings.advanced?.modelsDirectory || paths.modelsDir,
            experimental: {
              ...prev.advanced.experimental,
              ...(savedSettings.advanced?.experimental ?? {}),
            },
          },
          appearance: { ...prev.appearance, ...(savedSettings.appearance ?? {}) },
          modelConfigs: normalizedModelConfigs,
        }));
      } else {
        setSettings((prev) => ({
          ...prev,
          advanced: { ...prev.advanced, modelsDirectory: paths.modelsDir },
        }));
      }

      if (isNative) {
        setDictations(savedDictations ?? []);
        const [nativeInstalled, nativePartial, nativeNotices] = await Promise.all([
          bridge.listInstalledModels(),
          bridge.listPartialModels(),
          bridge.getNotices(),
        ]);
        if (mounted) {
          setInstalledModelIds(nativeInstalled);
          setPartialModelIds(nativePartial);
          setNotices(nativeNotices);
        }
      } else {
        if (savedDictations) {
          setDictations(savedDictations);
        }
        const savedInstalled = bridge.loadInstalledModelsLocal();
        if (savedInstalled && savedInstalled.length > 0) {
          setInstalledModelIds(savedInstalled);
        }
      }
    })();
    return () => {
      mounted = false;
    };
  }, [isNative]);

  // Subscribe to native Rust events when running in Tauri
  useEffect(() => {
    if (!isNative) return;
    let active = true;
    const unlisteners: Array<() => void> = [];

    (async () => {
      const u1 = await bridge.listenEvent<PipelineState>('voca://pipeline-state', (st) => {
        if (!active) return;
        setNativePipelineState(st);
        if (st === 'idle') {
          setNativeLiveTranscript('');
        }
        if (st === 'transcribing' || st === 'ready') {
          setModelLoadedInMemory(true);
        }
      });
      const u2 = await bridge.listenEvent<number[]>('voca://audio-levels', (lv) => {
        if (active && Array.isArray(lv)) setNativeAudioLevels(lv);
      });
      const u3 = await bridge.listenEvent<DictationEntry>('voca://dictation-complete', (entry) => {
        if (!active) return;
        const spec = MODELS_CATALOG.find((m) => m.id === entry.modelId);
        const enriched: DictationEntry = {
          ...entry,
          modelName: spec?.name ?? entry.modelName,
        };
        setDictations((prev) => [enriched, ...prev]);
        if (enriched.wordCount > 0) {
          showToast('Transcribed & pasted');
        }
      });
      const u4 = await bridge.listenEvent<DownloadProgressPayload>(
        'voca://model-download-progress',
        (payload) => {
          if (!active) return;
          if (payload.modelId === 'silero-vad') return;
          if (payload.progress >= 100) {
            setDownloadingModels((prev) => {
              const next = { ...prev };
              delete next[payload.modelId];
              return next;
            });
            setInstalledModelIds((prev) =>
              prev.includes(payload.modelId) ? prev : [...prev, payload.modelId]
            );
          } else {
            setDownloadingModels((prev) => ({ ...prev, [payload.modelId]: payload.progress }));
          }
        }
      );
      const u5 = await bridge.listenEvent<void>('voca://model-unloaded', () => {
        if (active) setModelLoadedInMemory(false);
      });
      const u6 = await bridge.listenEvent<string>('voca://pipeline-error', (errMsg) => {
        if (active && errMsg) showToast(errMsg);
      });
      const u7 = await bridge.listenEvent<AppNotice[]>('voca://notices-changed', (nextNotices) => {
        if (active && Array.isArray(nextNotices)) setNotices(nextNotices);
      });
      const u8 = await bridge.listenEvent<StreamTextPayload>('voca://stream-text', (payload) => {
        if (active && payload) {
          setNativeLiveTranscript(`${payload.committed ?? ''}${payload.tentative ?? ''}`.trim());
        }
      });
      const u9 = await bridge.listenEvent<AppSettings>('voca://settings-changed', (nextSettings) => {
        if (active && nextSettings) {
          setSettings((prev) => ({ ...prev, ...nextSettings }));
        }
      });

      unlisteners.push(u1, u2, u3, u4, u5, u6, u7, u8, u9);
    })();

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, [isNative, showToast]);

  // Theme application (Obsidian vs Pearl vs System)
  useEffect(() => {
    const applyTheme = () => {
      const mode = settings.appearance.theme;
      const prefersLight =
        window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches;
      const resolvedLight = mode === 'pearl' || (mode === 'system' && prefersLight);
      if (resolvedLight) {
        document.documentElement.setAttribute('data-theme', 'light');
      } else {
        document.documentElement.removeAttribute('data-theme');
      }
    };

    applyTheme();
    const mq = window.matchMedia('(prefers-color-scheme: light)');
    mq.addEventListener?.('change', applyTheme);
    return () => mq.removeEventListener?.('change', applyTheme);
  }, [settings.appearance.theme]);

  const updateSettings = useCallback((updater: (prev: AppSettings) => AppSettings) => {
    setSettings((prev) => {
      const next = updater(prev);
      bridge.saveSettings(next).catch(() => undefined);
      return next;
    });
  }, []);

  const activeModel = useMemo(() => {
    return (
      MODELS_CATALOG.find((m) => m.id === settings.selectedModelId) ??
      MODELS_CATALOG[0]
    );
  }, [settings.selectedModelId]);

  const activeModelConfig = useMemo(() => {
    return settings.modelConfigs[activeModel.id] ?? buildDefaultModelConfig(activeModel);
  }, [activeModel, settings.modelConfigs]);

  const updateActiveModelConfig = useCallback(
    (patch: Partial<ModelConfig>) => {
      updateSettings((prev) => {
        const current = prev.modelConfigs[activeModel.id] ?? buildDefaultModelConfig(activeModel);
        return {
          ...prev,
          modelConfigs: {
            ...prev.modelConfigs,
            [activeModel.id]: { ...current, ...patch },
          },
        };
      });
    },
    [activeModel, updateSettings]
  );

  const insights = useMemo(() => computeInsights(dictations), [dictations]);

  const handleDictationComplete = useCallback(
    (text: string, durationSec: number) => {
      const words = text.trim().split(/\s+/).filter(Boolean).length;
      const entry: DictationEntry = {
        id: `dict-${Date.now()}`,
        text,
        createdAt: new Date().toISOString(),
        durationSec,
        wordCount: words,
        modelId: activeModel.id,
        modelName: activeModel.name,
        language:
          activeModelConfig.inputLanguage === 'auto'
            ? settings.selectedLanguages[0] ?? 'en'
            : activeModelConfig.inputLanguage,
        targetApp: 'Voca Preview',
      };
      setDictations((prev) => {
        const next = [entry, ...prev];
        bridge.saveDictation(entry, next).catch(() => undefined);
        return next;
      });
      setModelLoadedInMemory(settings.advanced.unloadModelPolicy !== 'immediate');
      showToast('Dictation captured');
    },
    [
      activeModel.id,
      activeModel.name,
      activeModelConfig.inputLanguage,
      settings.advanced.unloadModelPolicy,
      settings.selectedLanguages,
      showToast,
    ]
  );

  const recorder = useVoiceRecorder({
    language:
      activeModelConfig.inputLanguage === 'auto'
        ? settings.selectedLanguages[0] ?? 'en'
        : activeModelConfig.inputLanguage,
    modelName: activeModel.name,
    onComplete: handleDictationComplete,
    onCancel: () => showToast('Dictation cancelled'),
  });

  const effectivePipelineState: PipelineState = isNative
    ? nativePipelineState
    : testPillActive && recorder.pipelineState === 'idle'
      ? 'listening'
      : recorder.pipelineState;

  const effectiveAudioLevels = isNative ? nativeAudioLevels : recorder.audioLevels;

  const startDictation = useCallback(() => {
    setTestPillActive(false);
    if (isNative) {
      bridge.startRecording().catch((err) => showToast(String(err)));
      return;
    }
    setModelLoadedInMemory(true);
    recorder.start();
  }, [isNative, recorder, showToast]);

  const stopDictation = useCallback(() => {
    if (isNative) {
      bridge.stopAndTranscribe().catch((err) => showToast(String(err)));
      return;
    }
    recorder.stop();
  }, [isNative, recorder, showToast]);

  const cancelDictation = useCallback(() => {
    setTestPillActive(false);
    if (isNative) {
      bridge.cancelRecording().catch(() => undefined);
      return;
    }
    recorder.cancel();
  }, [isNative, recorder]);

  const toggleDictation = useCallback(() => {
    if (effectivePipelineState === 'listening') {
      stopDictation();
    } else if (effectivePipelineState === 'idle') {
      startDictation();
    }
  }, [effectivePipelineState, startDictation, stopDictation]);

  const isPillVisible =
    settings.advanced.overlayPosition !== 'hidden' &&
    (effectivePipelineState !== 'idle' || testPillActive);

  // Web preview shortcut listener (in native Tauri, Rust global-shortcut handles this globally)
  useEffect(() => {
    if (isNative) return;

    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.getAttribute('data-shortcut-recorder') === 'true')
      ) {
        return;
      }

      if (
        settings.general.cancelOnShortcut &&
        recorder.pipelineState === 'listening' &&
        matchesShortcut(e, settings.general.cancelShortcut)
      ) {
        e.preventDefault();
        toggledSmartRef.current = false;
        cancelDictation();
        return;
      }

      if (matchesShortcut(e, settings.general.transcribeShortcut)) {
        e.preventDefault();
        if (e.repeat) return;

        pressStartRef.current = performance.now();
        if (recorder.pipelineState === 'listening') {
          toggledSmartRef.current = false;
          stopDictation();
        } else {
          toggledSmartRef.current = false;
          startDictation();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (
        recorder.pipelineState !== 'listening' ||
        !matchesShortcut(e, settings.general.transcribeShortcut)
      ) {
        return;
      }

      const heldMs = performance.now() - pressStartRef.current;
      if (settings.general.shortcutBehavior === 'hold') {
        if (settings.general.cancelOnShortTap && heldMs < 250) {
          cancelDictation();
        } else {
          stopDictation();
        }
      } else if (settings.general.shortcutBehavior === 'smart') {
        if (heldMs >= 300) {
          stopDictation();
        } else {
          toggledSmartRef.current = true;
        }
      }
    };

    const onBlur = () => {
      if (settings.general.cancelOnFocusChange && recorder.pipelineState === 'listening') {
        cancelDictation();
      }
    };

    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
      window.removeEventListener('blur', onBlur);
    };
  }, [
    cancelDictation,
    isNative,
    recorder.pipelineState,
    settings.general,
    startDictation,
    stopDictation,
  ]);

  const deleteDictation = useCallback((id: string) => {
    setDictations((prev) => {
      const next = prev.filter((item) => item.id !== id);
      bridge.deleteDictation(id, next).catch(() => undefined);
      return next;
    });
  }, []);

  const clearDictations = useCallback(() => {
    setDictations([]);
    bridge.clearDictations().catch(() => undefined);
    showToast('Dictation history cleared');
  }, [showToast]);

  const playDictationAudio = useCallback(
    (audioFile: string) => {
      bridge
        .playDictationAudio(audioFile, settings.advanced.audioFeedbackVolume)
        .catch((err) => showToast(String(err)));
    },
    [settings.advanced.audioFeedbackVolume, showToast]
  );

  const retryDictation = useCallback(
    (id: string) => {
      if (!isNative) {
        showToast('Audio retry requires the native Voca desktop app');
        return;
      }
      setRetryingId(id);
      bridge
        .retryDictation(id)
        .then((updated) => {
          if (!updated) return;
          const spec = MODELS_CATALOG.find((m) => m.id === updated.modelId);
          const enriched: DictationEntry = {
            ...updated,
            modelName: spec?.name ?? updated.modelName,
          };
          setDictations((prev) => prev.map((d) => (d.id === id ? enriched : d)));
          showToast('Retried transcription with current model');
        })
        .catch((err) => showToast(String(err)))
        .finally(() => setRetryingId((curr) => (curr === id ? null : curr)));
    },
    [isNative, showToast]
  );

  const cancelDownload = useCallback(
    (modelId: string) => {
      if (isNative) {
        bridge
          .cancelModelDownload(modelId)
          .then(() => bridge.listPartialModels())
          .then((partials) => setPartialModelIds(partials))
          .catch(() => undefined);
      }
      setDownloadingModels((prev) => {
        if (prev[modelId] === undefined) return prev;
        const next = { ...prev };
        delete next[modelId];
        return next;
      });
      showToast('Download paused (partial progress saved)');
    },
    [isNative, showToast]
  );

  const downloadModel = useCallback(
    (modelId: string) => {
      if (installedModelIds.includes(modelId)) return;

      if (!isNative) {
        showToast('Model downloads require the native Voca desktop app (.exe)');
        return;
      }

      const spec = MODELS_CATALOG.find((m) => m.id === modelId);
      setDownloadingModels((prev) => ({ ...prev, [modelId]: 1 }));
      bridge
        .downloadModel(modelId)
        .then(async () => {
          const [diskInstalled, diskPartial] = await Promise.all([
            bridge.listInstalledModels(),
            bridge.listPartialModels(),
          ]);
          setInstalledModelIds(diskInstalled);
          setPartialModelIds(diskPartial);
          setDownloadingModels((prev) => {
            const next = { ...prev };
            delete next[modelId];
            return next;
          });
          showToast(`${spec?.name ?? 'Model'} downloaded — click Use to activate`);
        })
        .catch(async (err) => {
          const diskPartial = await bridge.listPartialModels().catch(() => []);
          setPartialModelIds(diskPartial);
          setDownloadingModels((prev) => {
            const next = { ...prev };
            delete next[modelId];
            return next;
          });
          showToast(String(err));
        });
    },
    [installedModelIds, isNative, showToast]
  );

  const deleteModel = useCallback(
    (modelId: string) => {
      if (!isNative && installedModelIds.length <= 1) {
        showToast('Keep at least one model installed');
        return;
      }
      setInstalledModelIds((prev) => {
        const next = prev.filter((id) => id !== modelId);
        if (!isNative) bridge.saveInstalledModelsLocal(next);
        if (settings.selectedModelId === modelId && next.length > 0) {
          updateSettings((s) => ({ ...s, selectedModelId: next[0] }));
        }
        return next;
      });
      bridge.deleteModelFiles(modelId).catch(() => undefined);
      showToast('Model removed from disk');
    },
    [installedModelIds.length, isNative, settings.selectedModelId, showToast, updateSettings]
  );

  const selectModel = useCallback(
    (modelId: string) => {
      if (!installedModelIds.includes(modelId)) return;
      const model = MODELS_CATALOG.find((m) => m.id === modelId);
      updateSettings((prev) => {
        const nextModelConfigs =
          model && !prev.modelConfigs[modelId]
            ? { ...prev.modelConfigs, [modelId]: buildDefaultModelConfig(model) }
            : prev.modelConfigs;
        return {
          ...prev,
          selectedModelId: modelId,
          modelConfigs: nextModelConfigs,
        };
      });
      setModelLoadedInMemory(true);
      if (model) showToast(`Now using ${model.name}`);
    },
    [installedModelIds, showToast, updateSettings]
  );

  const toggleSelectedLanguage = useCallback(
    (code: LanguageCode) => {
      updateSettings((prev) => {
        const exists = prev.selectedLanguages.includes(code);
        if (exists && prev.selectedLanguages.length === 1) {
          return prev;
        }
        const nextLangs = exists
          ? prev.selectedLanguages.filter((l) => l !== code)
          : [...prev.selectedLanguages, code];
        return { ...prev, selectedLanguages: nextLangs };
      });
    },
    [updateSettings]
  );

  const setSelectedLanguages = useCallback(
    (langs: LanguageCode[]) => {
      if (langs.length === 0) return;
      updateSettings((prev) => ({ ...prev, selectedLanguages: langs }));
    },
    [updateSettings]
  );

  const unloadModelNow = useCallback(() => {
    setModelLoadedInMemory(false);
    bridge.unloadActiveModel().catch(() => undefined);
    showToast(`${activeModel.name} unloaded from memory`);
  }, [activeModel.name, showToast]);

  const triggerOverlayTest = useCallback(() => {
    if (settings.advanced.overlayPosition === 'hidden') {
      showToast('Overlay position is currently set to Hidden');
      return;
    }
    setTestPillActive(true);
    if (isNative) {
      bridge.setPillState(true, settings.advanced.overlayPosition).catch(() => undefined);
    }
    if (testTimerRef.current) window.clearTimeout(testTimerRef.current);
    testTimerRef.current = window.setTimeout(() => {
      setTestPillActive(false);
      if (isNative) {
        bridge.setPillState(false, settings.advanced.overlayPosition).catch(() => undefined);
      }
    }, 3000);
  }, [isNative, settings.advanced.overlayPosition, showToast]);

  const dismissNotice = useCallback((source: NoticeSource, code: NoticeCode) => {
    setNotices((prev) => prev.filter((n) => !(n.source === source && n.code === code)));
    bridge.dismissNotice(source, code).catch(() => undefined);
  }, []);

  const value: VocaContextValue = {
    activeNav,
    setActiveNav,
    settings,
    updateSettings,
    dictations,
    insights,
    deleteDictation,
    clearDictations,
    retryingId,
    retryDictation,
    playDictationAudio,
    installedModelIds,
    partialModelIds,
    downloadingModels,
    downloadModel,
    cancelDownload,
    deleteModel,
    selectModel,
    activeModel,
    activeModelConfig,
    updateActiveModelConfig,
    toggleSelectedLanguage,
    setSelectedLanguages,
    audioDevices,
    modelLoadedInMemory,
    unloadModelNow,
    appPaths,
    pipelineState: effectivePipelineState,
    liveTranscript: isNative ? nativeLiveTranscript : recorder.liveTranscript,
    audioLevels: effectiveAudioLevels,
    isPillVisible,
    startDictation,
    stopDictation,
    cancelDictation,
    toggleDictation,
    triggerOverlayTest,
    notices,
    dismissNotice,
    toastMessage,
    showToast,
  };

  return <VocaContext.Provider value={value}>{children}</VocaContext.Provider>;
};

export function useVoca(): VocaContextValue {
  const ctx = useContext(VocaContext);
  if (!ctx) throw new Error('useVoca must be used inside VocaProvider');
  return ctx;
}
