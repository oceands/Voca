import { create } from 'zustand';
import { normalizeLanguageCode } from '../data/languages';
import { buildDefaultModelConfig, getModelById } from '../data/modelsCatalog';
import { bridge, isTauriRuntime } from '../lib/bridge';
import type {
  AppPaths,
  AppSettings,
  DictionaryEntry,
  LanguageCode,
  ModelConfig,
  NavSection,
  ShortcutBehavior,
} from '../types/voca';
import { useModelStore } from './modelStore';

const DEFAULT_SETTINGS: AppSettings = {
  selectedModelId: 'whisper-small',
  selectedLanguages: ['en', 'hi'],
  onboardingCompleted: false,
  onboardingStep: 0,
  onboardingVersion: 1,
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

let toastTimer: number | null = null;

function normalizeLoadedSettings(
  prev: AppSettings,
  savedSettings: AppSettings,
  modelsDirFallback: string
): AppSettings {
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

  const legacyCompleted =
    typeof savedSettings.onboardingCompleted === 'boolean'
      ? savedSettings.onboardingCompleted
      : true;

  return {
    ...prev,
    ...savedSettings,
    onboardingCompleted: legacyCompleted,
    onboardingStep: savedSettings.onboardingStep ?? prev.onboardingStep,
    onboardingVersion: savedSettings.onboardingVersion ?? prev.onboardingVersion,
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
      modelsDirectory: savedSettings.advanced?.modelsDirectory || modelsDirFallback,
      experimental: {
        ...prev.advanced.experimental,
        ...(savedSettings.advanced?.experimental ?? {}),
      },
    },
    appearance: { ...prev.appearance, ...(savedSettings.appearance ?? {}) },
    modelConfigs: normalizedModelConfigs,
  };
}

interface SettingsStoreState {
  activeNav: NavSection;
  sidebarCollapsed: boolean;
  settingsHydrated: boolean;
  settings: AppSettings;
  appPaths: AppPaths | null;
  toastMessage: string | null;
  setActiveNav: (nav: NavSection) => void;
  toggleSidebar: () => void;
  showToast: (msg: string) => void;
  hydrateSettings: () => Promise<void>;
  applyExternalSettings: (next: AppSettings) => void;
  updateSettings: (updater: (prev: AppSettings) => AppSettings) => void;
  completeOnboarding: () => void;
  resetOnboarding: () => void;
  setOnboardingStep: (step: number) => void;
  updateDictionary: (entries: DictionaryEntry[]) => void;
  updateActiveModelConfig: (patch: Partial<ModelConfig>) => void;
  selectModel: (modelId: string) => void;
  toggleSelectedLanguage: (code: LanguageCode) => void;
  setSelectedLanguages: (langs: LanguageCode[]) => void;
}

export const useSettingsStore = create<SettingsStoreState>((set, get) => ({
  activeNav: 'home',
  sidebarCollapsed: false,
  settingsHydrated: false,
  settings: DEFAULT_SETTINGS,
  appPaths: null,
  toastMessage: null,

  setActiveNav: (nav) => set({ activeNav: nav }),
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),

  showToast: (msg) => {
    set({ toastMessage: msg });
    if (toastTimer) window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => set({ toastMessage: null }), 3200);
  },

  hydrateSettings: async () => {
    try {
      const [paths, savedSettings] = await Promise.all([
        bridge.getAppPaths(),
        bridge.loadSettings(),
      ]);
      set((state) => {
        const nextSettings = savedSettings
          ? normalizeLoadedSettings(state.settings, savedSettings, paths.modelsDir)
          : {
              ...state.settings,
              advanced: { ...state.settings.advanced, modelsDirectory: paths.modelsDir },
            };
        return { appPaths: paths, settings: nextSettings, settingsHydrated: true };
      });
    } catch {
      set({ settingsHydrated: true });
    }
  },

  applyExternalSettings: (next) => {
    set((state) => {
      const fallbackDir = state.appPaths?.modelsDir ?? state.settings.advanced.modelsDirectory;
      return {
        settings: normalizeLoadedSettings(state.settings, next, fallbackDir),
      };
    });
  },

  updateSettings: (updater) => {
    const next = updater(get().settings);
    set({ settings: next });
    bridge.saveSettings(next).catch(() => undefined);
  },

  completeOnboarding: () => {
    get().updateSettings((prev) => ({
      ...prev,
      onboardingCompleted: true,
      onboardingStep: 0,
    }));
  },

  resetOnboarding: () => {
    get().updateSettings((prev) => ({
      ...prev,
      onboardingCompleted: false,
      onboardingStep: 0,
    }));
  },

  setOnboardingStep: (step) => {
    const clamped = Math.max(0, Math.min(5, Math.floor(step)));
    if (get().settings.onboardingStep === clamped) return;
    get().updateSettings((prev) => ({
      ...prev,
      onboardingStep: clamped,
    }));
  },

  updateDictionary: (entries) => {
    const prev = get().settings;
    const next: AppSettings = {
      ...prev,
      general: {
        ...prev.general,
        customWords: [],
      },
      dictionary: entries,
    };
    set({ settings: next });
    bridge.updateDictionary(entries, next).catch(() => undefined);
  },

  updateActiveModelConfig: (patch) => {
    const prev = get().settings;
    const catalog = useModelStore.getState().catalog;
    const activeModel = getModelById(catalog, prev.selectedModelId) ?? catalog[0];
    if (!activeModel) return;
    const current = prev.modelConfigs[activeModel.id] ?? buildDefaultModelConfig(activeModel);
    const updatedCfg: ModelConfig = { ...current, ...patch };
    const next: AppSettings = {
      ...prev,
      modelConfigs: {
        ...prev.modelConfigs,
        [activeModel.id]: updatedCfg,
      },
    };
    set({ settings: next });
    bridge.updateModelConfig(activeModel.id, updatedCfg, next).catch(() => undefined);
  },

  selectModel: (modelId) => {
    const { installedModelIds, catalog, setModelLoadedInMemory } = useModelStore.getState();
    if (!installedModelIds.includes(modelId)) return;

    const model = getModelById(catalog, modelId);
    const prev = get().settings;
    const needsDefaultCfg = Boolean(model && !prev.modelConfigs[modelId]);
    const defaultCfg = model ? buildDefaultModelConfig(model) : undefined;
    const nextModelConfigs =
      needsDefaultCfg && defaultCfg
        ? { ...prev.modelConfigs, [modelId]: defaultCfg }
        : prev.modelConfigs;

    const next: AppSettings = {
      ...prev,
      selectedModelId: modelId,
      modelConfigs: nextModelConfigs,
    };
    set({ settings: next });

    if (isTauriRuntime()) {
      bridge.setSelectedModel(modelId, next).catch(() => undefined);
      if (needsDefaultCfg && defaultCfg) {
        bridge.updateModelConfig(modelId, defaultCfg, next).catch(() => undefined);
      }
    } else {
      bridge.saveSettings(next).catch(() => undefined);
    }

    setModelLoadedInMemory(true);
    if (model) {
      get().showToast(`Now using ${model.name}`);
    }
  },

  toggleSelectedLanguage: (code) => {
    get().updateSettings((prev) => {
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

  setSelectedLanguages: (langs) => {
    if (langs.length === 0) return;
    get().updateSettings((prev) => ({ ...prev, selectedLanguages: langs }));
  },
}));
