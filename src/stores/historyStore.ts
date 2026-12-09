import { create } from 'zustand';
import { bridge, isTauriRuntime } from '../lib/bridge';
import type { DictationEntry } from '../types/voca';
import { useModelStore } from './modelStore';
import { useSettingsStore } from './settingsStore';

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

const isNative = isTauriRuntime();

function enrichModelName(entry: DictationEntry): DictationEntry {
  const catalog = useModelStore.getState().catalog;
  const spec = catalog.find((m) => m.id === entry.modelId);
  return {
    ...entry,
    modelName: spec?.name ?? entry.modelName,
  };
}

interface HistoryStoreState {
  dictations: DictationEntry[];
  retryingId: string | null;
  hydrateHistory: () => Promise<void>;
  prependDictation: (entry: DictationEntry) => void;
  saveWebDictation: (entry: DictationEntry) => void;
  deleteDictation: (id: string) => void;
  clearDictations: () => void;
  playDictationAudio: (audioFile: string) => void;
  retryDictation: (id: string) => void;
}

export const useHistoryStore = create<HistoryStoreState>((set, get) => ({
  dictations: isNative ? [] : SEED_DICTATIONS,
  retryingId: null,

  hydrateHistory: async () => {
    const saved = await bridge.loadDictations(null, null);
    if (isTauriRuntime()) {
      set({ dictations: (saved ?? []).map(enrichModelName) });
    } else if (saved) {
      set({ dictations: saved });
    }
  },

  prependDictation: (entry) => {
    const enriched = enrichModelName(entry);
    set((state) => ({ dictations: [enriched, ...state.dictations] }));
    if (enriched.wordCount > 0) {
      useSettingsStore.getState().showToast('Transcribed & pasted');
    }
  },

  saveWebDictation: (entry) => {
    const next = [entry, ...get().dictations];
    set({ dictations: next });
    bridge.saveDictation(entry, next).catch(() => undefined);
  },

  deleteDictation: (id) => {
    const next = get().dictations.filter((item) => item.id !== id);
    set({ dictations: next });
    bridge.deleteDictation(id, next).catch(() => undefined);
  },

  clearDictations: () => {
    set({ dictations: [] });
    bridge.clearDictations().catch(() => undefined);
    useSettingsStore.getState().showToast('Dictation history cleared');
  },

  playDictationAudio: (audioFile) => {
    const { settings, showToast } = useSettingsStore.getState();
    bridge
      .playDictationAudio(audioFile, settings.advanced.audioFeedbackVolume)
      .catch((err) => showToast(String(err)));
  },

  retryDictation: (id) => {
    const showToast = useSettingsStore.getState().showToast;
    if (!isTauriRuntime()) {
      showToast('Audio retry requires the native Voca desktop app');
      return;
    }
    set({ retryingId: id });
    bridge
      .retryDictation(id)
      .then((updated) => {
        if (!updated) return;
        const enriched = enrichModelName(updated);
        set((state) => ({
          dictations: state.dictations.map((d) => (d.id === id ? enriched : d)),
        }));
        showToast('Retried transcription with current model');
      })
      .catch((err) => showToast(String(err)))
      .finally(() =>
        set((state) => (state.retryingId === id ? { retryingId: null } : state))
      );
  },
}));
