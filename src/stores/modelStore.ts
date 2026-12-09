import { create } from 'zustand';
import {
  catalogModelToSpec,
  type ComputeTier,
  MODELS_CATALOG,
} from '../data/modelsCatalog';
import { bridge, isTauriRuntime, type DownloadProgressPayload } from '../lib/bridge';
import type { ModelSpec } from '../types/voca';
import { useSettingsStore } from './settingsStore';

interface ModelStoreState {
  catalog: ModelSpec[];
  installedModelIds: string[];
  partialModelIds: string[];
  downloadingModels: Record<string, number>;
  modelLoadedInMemory: boolean;
  computeTier: ComputeTier;
  hydrateModels: () => Promise<void>;
  downloadModel: (modelId: string) => void;
  cancelDownload: (modelId: string) => void;
  discardPartialDownload: (modelId: string) => void;
  deleteModel: (modelId: string) => void;
  unloadModelNow: () => void;
  handleDownloadProgress: (payload: DownloadProgressPayload) => void;
  setModelLoadedInMemory: (loaded: boolean) => void;
  setComputeTier: (tier: ComputeTier) => void;
}

const isNative = isTauriRuntime();

export const useModelStore = create<ModelStoreState>((set, get) => ({
  catalog: MODELS_CATALOG,
  installedModelIds: isNative ? [] : ['whisper-small', 'qwen3-asr-0.6b'],
  partialModelIds: [],
  downloadingModels: {},
  modelLoadedInMemory: !isNative,
  computeTier: 'gpu',

  hydrateModels: async () => {
    const root = await bridge.getModelCatalog().catch(() => null);
    if (root?.models?.length) {
      set({ catalog: root.models.map(catalogModelToSpec) });
    }

    if (isTauriRuntime()) {
      const [installed, partial, devices] = await Promise.all([
        bridge.listInstalledModels(),
        bridge.listPartialModels(),
        bridge.probeComputeDevices().catch(() => []),
      ]);
      const hasGpu =
        devices.length === 0 || devices.some((d) => d.kind.toLowerCase() !== 'cpu');
      set({
        installedModelIds: installed,
        partialModelIds: partial,
        computeTier: hasGpu ? 'gpu' : 'cpu',
      });
    } else {
      const savedInstalled = bridge.loadInstalledModelsLocal();
      if (savedInstalled && savedInstalled.length > 0) {
        set({ installedModelIds: savedInstalled });
      }
    }
  },

  handleDownloadProgress: (payload) => {
    if (payload.modelId === 'silero-vad') return;
    if (payload.progress >= 100) {
      set((state) => {
        const nextDownloads = { ...state.downloadingModels };
        delete nextDownloads[payload.modelId];
        const nextInstalled = state.installedModelIds.includes(payload.modelId)
          ? state.installedModelIds
          : [...state.installedModelIds, payload.modelId];
        return {
          downloadingModels: nextDownloads,
          installedModelIds: nextInstalled,
        };
      });
    } else {
      set((state) => ({
        downloadingModels: {
          ...state.downloadingModels,
          [payload.modelId]: payload.progress,
        },
      }));
    }
  },

  cancelDownload: (modelId) => {
    const showToast = useSettingsStore.getState().showToast;
    if (isTauriRuntime()) {
      bridge
        .cancelModelDownload(modelId)
        .then(() => bridge.listPartialModels())
        .then((partials) => set({ partialModelIds: partials }))
        .catch(() => undefined);
    }
    set((state) => {
      if (state.downloadingModels[modelId] === undefined) return state;
      const next = { ...state.downloadingModels };
      delete next[modelId];
      return { downloadingModels: next };
    });
    showToast('Download paused (partial progress saved)');
  },

  discardPartialDownload: (modelId) => {
    const showToast = useSettingsStore.getState().showToast;
    set((state) => ({
      partialModelIds: state.partialModelIds.filter((id) => id !== modelId),
    }));
    if (isTauriRuntime()) {
      bridge
        .deleteModelFiles(modelId)
        .then(() => bridge.listPartialModels())
        .then((partials) => set({ partialModelIds: partials }))
        .catch(() => undefined);
    }
    showToast('Partial download cancelled');
  },

  downloadModel: (modelId) => {
    const { installedModelIds, catalog } = get();
    if (installedModelIds.includes(modelId)) return;
    const showToast = useSettingsStore.getState().showToast;

    if (!isTauriRuntime()) {
      showToast('Model downloads require the native Voca desktop app');
      return;
    }

    const spec = catalog.find((m) => m.id === modelId);
    set((state) => ({
      downloadingModels: { ...state.downloadingModels, [modelId]: 1 },
    }));

    bridge
      .downloadModel(modelId)
      .then(async () => {
        const [diskInstalled, diskPartial] = await Promise.all([
          bridge.listInstalledModels(),
          bridge.listPartialModels(),
        ]);
        set((state) => {
          const nextDownloads = { ...state.downloadingModels };
          delete nextDownloads[modelId];
          return {
            installedModelIds: diskInstalled,
            partialModelIds: diskPartial,
            downloadingModels: nextDownloads,
          };
        });
        showToast(`${spec?.name ?? 'Model'} downloaded — click Use to activate`);
      })
      .catch(async (err) => {
        const diskPartial = await bridge.listPartialModels().catch(() => []);
        set((state) => {
          const nextDownloads = { ...state.downloadingModels };
          delete nextDownloads[modelId];
          return {
            partialModelIds: diskPartial,
            downloadingModels: nextDownloads,
          };
        });
        showToast(String(err));
      });
  },

  deleteModel: (modelId) => {
    const { installedModelIds } = get();
    const { settings, updateSettings, showToast } = useSettingsStore.getState();

    if (!isTauriRuntime() && installedModelIds.length <= 1) {
      showToast('Keep at least one model installed');
      return;
    }

    const next = installedModelIds.filter((id) => id !== modelId);
    set({ installedModelIds: next });
    if (!isTauriRuntime()) {
      bridge.saveInstalledModelsLocal(next);
    }
    if (settings.selectedModelId === modelId && next.length > 0) {
      updateSettings((s) => ({ ...s, selectedModelId: next[0] }));
    }
    bridge.deleteModelFiles(modelId).catch(() => undefined);
    showToast('Model removed from disk');
  },

  unloadModelNow: () => {
    const { catalog } = get();
    const { settings, showToast } = useSettingsStore.getState();
    const activeModel = catalog.find((m) => m.id === settings.selectedModelId) ?? catalog[0];
    set({ modelLoadedInMemory: false });
    bridge.unloadActiveModel().catch(() => undefined);
    showToast(`${activeModel?.name ?? 'Model'} unloaded from memory`);
  },

  setModelLoadedInMemory: (loaded) => set({ modelLoadedInMemory: loaded }),
  setComputeTier: (computeTier) => set({ computeTier }),
}));
