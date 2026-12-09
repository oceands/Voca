import { useCallback, useEffect, useRef } from 'react';
import { getModelById } from '../data/modelsCatalog';
import { bridge, isTauriRuntime } from '../lib/bridge';
import { useVoiceRecorder } from '../lib/useVoiceRecorder';
import type { DictationEntry } from '../types/voca';
import { useHistoryStore } from './historyStore';
import { useModelStore } from './modelStore';
import { useNoticeStore } from './noticeStore';
import { registerWebRecorderActions, usePipelineStore } from './pipelineStore';
import { useSettingsStore } from './settingsStore';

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

export function useAppBootstrap(): void {
  const theme = useSettingsStore((s) => s.settings.appearance.theme);
  const selectedModelId = useSettingsStore((s) => s.settings.selectedModelId);
  const selectedLanguages = useSettingsStore((s) => s.settings.selectedLanguages);
  const modelConfigs = useSettingsStore((s) => s.settings.modelConfigs);
  const generalSettings = useSettingsStore((s) => s.settings.general);
  const unloadPolicy = useSettingsStore((s) => s.settings.advanced.unloadModelPolicy);
  const catalog = useModelStore((s) => s.catalog);

  const activeModel = getModelById(catalog, selectedModelId) ?? catalog[0];
  const activeInputLang =
    modelConfigs[activeModel?.id ?? '']?.inputLanguage ?? 'auto';
  const resolvedLang =
    activeInputLang === 'auto' ? selectedLanguages[0] ?? 'en' : activeInputLang;

  // 1. Initial parallel hydration across stores
  useEffect(() => {
    useSettingsStore.getState().hydrateSettings().catch(() => undefined);
    useModelStore.getState().hydrateModels().catch(() => undefined);
    useHistoryStore.getState().hydrateHistory().catch(() => undefined);
    useNoticeStore.getState().hydrateNotices().catch(() => undefined);
    usePipelineStore.getState().refreshAudioDevices().catch(() => undefined);
  }, []);

  // 2. Native Tauri typed event subscriptions
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    const unlisteners: Array<() => void> = [];

    (async () => {
      const subs = await Promise.all([
        bridge.onPipelineState((st) => {
          if (!active) return;
          usePipelineStore.getState().setPipelineState(st);
          if (st === 'transcribing' || st === 'ready') {
            useModelStore.getState().setModelLoadedInMemory(true);
          }
        }),
        bridge.onAudioLevels((lv) => {
          if (active && Array.isArray(lv)) {
            usePipelineStore.getState().setAudioLevels(lv);
          }
        }),
        bridge.onDictationCompleted((entry) => {
          if (active) {
            useHistoryStore.getState().prependDictation(entry);
          }
        }),
        bridge.onDownloadProgress((payload) => {
          if (active) {
            useModelStore.getState().handleDownloadProgress(payload);
          }
        }),
        bridge.onModelUnloaded(() => {
          if (active) {
            useModelStore.getState().setModelLoadedInMemory(false);
          }
        }),
        bridge.onPipelineError((errMsg) => {
          if (active && errMsg) {
            useSettingsStore.getState().showToast(errMsg);
          }
        }),
        bridge.onNoticesUpdated((notices) => {
          if (active && Array.isArray(notices)) {
            useNoticeStore.getState().setNotices(notices);
          }
        }),
        bridge.onStreamText((payload) => {
          if (active && payload) {
            const combined = `${payload.committed ?? ''}${payload.tentative ?? ''}`.trim();
            usePipelineStore.getState().setLiveTranscript(combined);
          }
        }),
        bridge.onSettingsChanged((nextSettings) => {
          if (active && nextSettings) {
            useSettingsStore.getState().applyExternalSettings(nextSettings);
          }
        }),
      ]);

      if (!active) {
        subs.forEach((fn) => fn());
        return;
      }
      unlisteners.push(...subs);
    })();

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  // 3. Theme sync (Obsidian / Pearl / System)
  useEffect(() => {
    const applyTheme = () => {
      const prefersLight =
        window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches;
      const resolvedLight = theme === 'pearl' || (theme === 'system' && prefersLight);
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
  }, [theme]);

  // 4. Browser-preview microphone recorder & shortcut simulation (when outside Tauri)
  const isNative = isTauriRuntime();
  const handleWebComplete = useCallback(
    (text: string, durationSec: number) => {
      const words = text.trim().split(/\s+/).filter(Boolean).length;
      const entry: DictationEntry = {
        id: `dict-${Date.now()}`,
        text,
        createdAt: new Date().toISOString(),
        durationSec,
        wordCount: words,
        modelId: activeModel?.id ?? 'whisper-small',
        modelName: activeModel?.name ?? 'Whisper Small',
        language: resolvedLang,
        targetApp: 'Voca Preview',
      };
      useHistoryStore.getState().saveWebDictation(entry);
      useModelStore.getState().setModelLoadedInMemory(unloadPolicy !== 'immediate');
      useSettingsStore.getState().showToast('Dictation captured');
    },
    [activeModel?.id, activeModel?.name, resolvedLang, unloadPolicy]
  );

  const handleWebCancel = useCallback(() => {
    useSettingsStore.getState().showToast('Dictation cancelled');
  }, []);

  const recorder = useVoiceRecorder({
    language: resolvedLang,
    modelName: activeModel?.name ?? 'Whisper Small',
    onComplete: handleWebComplete,
    onCancel: handleWebCancel,
  });

  useEffect(() => {
    if (isNative) return;
    registerWebRecorderActions({
      start: recorder.start,
      stop: recorder.stop,
      cancel: recorder.cancel,
    });
    return () => registerWebRecorderActions(null);
  }, [isNative, recorder.cancel, recorder.start, recorder.stop]);

  useEffect(() => {
    if (isNative) return;
    usePipelineStore.getState().setPipelineState(recorder.pipelineState);
  }, [isNative, recorder.pipelineState]);

  useEffect(() => {
    if (isNative) return;
    usePipelineStore.getState().setLiveTranscript(recorder.liveTranscript);
  }, [isNative, recorder.liveTranscript]);

  useEffect(() => {
    if (isNative) return;
    usePipelineStore.getState().setAudioLevels(recorder.audioLevels);
  }, [isNative, recorder.audioLevels]);

  const pressStartRef = useRef<number>(0);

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
        generalSettings.cancelOnShortcut &&
        recorder.pipelineState === 'listening' &&
        matchesShortcut(e, generalSettings.cancelShortcut)
      ) {
        e.preventDefault();
        usePipelineStore.getState().cancelDictation();
        return;
      }

      if (matchesShortcut(e, generalSettings.transcribeShortcut)) {
        e.preventDefault();
        if (e.repeat) return;
        pressStartRef.current = performance.now();
        if (recorder.pipelineState === 'listening') {
          usePipelineStore.getState().stopDictation();
        } else {
          usePipelineStore.getState().startDictation();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (
        recorder.pipelineState !== 'listening' ||
        !matchesShortcut(e, generalSettings.transcribeShortcut)
      ) {
        return;
      }

      const heldMs = performance.now() - pressStartRef.current;
      if (generalSettings.shortcutBehavior === 'hold') {
        if (generalSettings.cancelOnShortTap && heldMs < 250) {
          usePipelineStore.getState().cancelDictation();
        } else {
          usePipelineStore.getState().stopDictation();
        }
      } else if (generalSettings.shortcutBehavior === 'smart') {
        if (heldMs >= 300) {
          usePipelineStore.getState().stopDictation();
        }
      }
    };

    const onBlur = () => {
      if (generalSettings.cancelOnFocusChange && recorder.pipelineState === 'listening') {
        usePipelineStore.getState().cancelDictation();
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
  }, [generalSettings, isNative, recorder.pipelineState]);
}
