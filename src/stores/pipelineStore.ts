import { create } from 'zustand';
import { bridge, isTauriRuntime } from '../lib/bridge';
import type { PipelineState } from '../types/voca';
import { useModelStore } from './modelStore';
import { useSettingsStore } from './settingsStore';

interface WebRecorderActions {
  start: () => void;
  stop: () => void;
  cancel: () => void;
}

let webRecorderActions: WebRecorderActions | null = null;
let testTimer: number | null = null;

export function registerWebRecorderActions(actions: WebRecorderActions | null): void {
  webRecorderActions = actions;
}

interface PipelineStoreState {
  pipelineState: PipelineState;
  liveTranscript: string;
  audioLevels: number[];
  audioDevices: string[];
  testPillActive: boolean;
  setPipelineState: (state: PipelineState) => void;
  setLiveTranscript: (text: string) => void;
  setAudioLevels: (levels: number[]) => void;
  refreshAudioDevices: () => Promise<void>;
  startDictation: () => void;
  stopDictation: () => void;
  cancelDictation: () => void;
  toggleDictation: () => void;
  triggerOverlayTest: () => void;
}

export const usePipelineStore = create<PipelineStoreState>((set, get) => ({
  pipelineState: 'idle',
  liveTranscript: '',
  audioLevels: Array(9).fill(0.15),
  audioDevices: ['System Default Microphone'],
  testPillActive: false,

  setPipelineState: (pipelineState) =>
    set((state) => ({
      pipelineState,
      liveTranscript: pipelineState === 'idle' ? '' : state.liveTranscript,
    })),

  setLiveTranscript: (liveTranscript) => set({ liveTranscript }),

  setAudioLevels: (audioLevels) => set({ audioLevels }),

  refreshAudioDevices: async () => {
    const devices = await bridge.listAudioDevices();
    set({ audioDevices: devices });
  },

  startDictation: () => {
    set({ testPillActive: false });
    const showToast = useSettingsStore.getState().showToast;
    if (isTauriRuntime()) {
      bridge.startRecording().catch((err) => showToast(String(err)));
      return;
    }
    useModelStore.getState().setModelLoadedInMemory(true);
    webRecorderActions?.start();
  },

  stopDictation: () => {
    const showToast = useSettingsStore.getState().showToast;
    if (isTauriRuntime()) {
      bridge.stopAndTranscribe().catch((err) => showToast(String(err)));
      return;
    }
    webRecorderActions?.stop();
  },

  cancelDictation: () => {
    set({ testPillActive: false });
    if (isTauriRuntime()) {
      bridge.cancelRecording().catch(() => undefined);
      return;
    }
    webRecorderActions?.cancel();
  },

  toggleDictation: () => {
    const { pipelineState, startDictation, stopDictation } = get();
    if (pipelineState === 'listening') {
      stopDictation();
    } else if (pipelineState === 'idle') {
      startDictation();
    }
  },

  triggerOverlayTest: () => {
    const { settings, showToast } = useSettingsStore.getState();
    const pos = settings.advanced.overlayPosition;
    if (pos === 'hidden') {
      showToast('Overlay position is currently set to Hidden');
      return;
    }
    set({ testPillActive: true });
    if (isTauriRuntime()) {
      bridge.setPillState(true, pos).catch(() => undefined);
    }
    if (testTimer) window.clearTimeout(testTimer);
    testTimer = window.setTimeout(() => {
      set({ testPillActive: false });
      if (isTauriRuntime()) {
        bridge.setPillState(false, pos).catch(() => undefined);
      }
    }, 3000);
  },
}));
