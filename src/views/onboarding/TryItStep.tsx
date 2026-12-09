import React, { useEffect, useRef, useState } from 'react';
import { ArrowDownToLine, CheckCircle2, Mic, Square } from 'lucide-react';
import { getModelById } from '../../data/modelsCatalog';
import { bridge, isTauriRuntime } from '../../lib/bridge';
import {
  createDomKeyMonitor,
  isMacPlatform,
  matchesShortcutCombo,
} from '../../lib/shortcutCapture';
import { useHistoryStore } from '../../stores/historyStore';
import { useModelStore } from '../../stores/modelStore';
import { usePipelineStore } from '../../stores/pipelineStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { DictationEntry } from '../../types/voca';

interface TryItStepProps {
  starterModelId: string;
  practiceEntry: DictationEntry | null;
  onPracticeCaptured: (entry: DictationEntry) => void;
}

export const TryItStep: React.FC<TryItStepProps> = ({
  starterModelId,
  practiceEntry,
  onPracticeCaptured,
}) => {
  const settings = useSettingsStore((s) => s.settings);
  const selectModel = useSettingsStore((s) => s.selectModel);
  const catalog = useModelStore((s) => s.catalog);
  const installedModelIds = useModelStore((s) => s.installedModelIds);
  const downloadingModels = useModelStore((s) => s.downloadingModels);
  const downloadModel = useModelStore((s) => s.downloadModel);

  const pipelineState = usePipelineStore((s) => s.pipelineState);
  const liveTranscript = usePipelineStore((s) => s.liveTranscript);
  const startDictation = usePipelineStore((s) => s.startDictation);
  const stopDictation = usePipelineStore((s) => s.stopDictation);
  const dictations = useHistoryStore((s) => s.dictations);

  const [noteText, setNoteText] = useState(practiceEntry?.text ?? '');
  const baselineTopIdRef = useRef<string | null>(dictations[0]?.id ?? null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const pressStartRef = useRef<number>(0);
  const comboHeldRef = useRef<boolean>(false);
  const onPracticeCapturedRef = useRef(onPracticeCaptured);
  onPracticeCapturedRef.current = onPracticeCaptured;

  const generalRef = useRef(settings.general);
  generalRef.current = settings.general;

  const activeModelId = installedModelIds.includes(starterModelId)
    ? starterModelId
    : settings.selectedModelId;
  const targetModel = getModelById(catalog, starterModelId) ?? getModelById(catalog, activeModelId);
  const downloadProgress = downloadingModels[starterModelId];
  const isDownloading = downloadProgress !== undefined;
  const starterInstalled = installedModelIds.includes(starterModelId);
  const anyInstalled = installedModelIds.length > 0;

  useEffect(() => {
    textareaRef.current?.focus();
    if (isTauriRuntime()) {
      bridge.setShortcutKeyMonitor(false).catch(() => undefined);
      bridge.setShortcutDictationEnabled(true).catch(() => undefined);
    }
  }, []);

  // In-window capture-phase shortcut handler so dictation works even when Voca's WebView has focus
  useEffect(() => {
    const monitor = createDomKeyMonitor(isMacPlatform());

    const onKeyDown = (e: KeyboardEvent) => {
      const g = generalRef.current;
      const held = monitor.handleKeyDown(e);

      const pipe = usePipelineStore.getState();
      if (
        g.cancelOnShortcut &&
        pipe.pipelineState === 'listening' &&
        matchesShortcutCombo(g.cancelShortcut, held)
      ) {
        e.preventDefault();
        comboHeldRef.current = false;
        pipe.cancelDictation();
        return;
      }

      const matched = matchesShortcutCombo(g.transcribeShortcut, held);
      if (matched && !comboHeldRef.current) {
        comboHeldRef.current = true;
        e.preventDefault();
        pressStartRef.current = performance.now();
        if (pipe.pipelineState === 'idle') {
          pipe.startDictation();
        } else if (pipe.pipelineState === 'listening') {
          pipe.stopDictation();
        }
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      const g = generalRef.current;
      const held = monitor.handleKeyUp(e);
      if (!comboHeldRef.current) return;

      const stillMatched = matchesShortcutCombo(g.transcribeShortcut, held);
      if (stillMatched) return;

      comboHeldRef.current = false;
      const pipe = usePipelineStore.getState();
      if (pipe.pipelineState !== 'listening') return;

      const heldMs = performance.now() - pressStartRef.current;
      if (g.shortcutBehavior === 'hold') {
        if (g.cancelOnShortTap && heldMs < 250) {
          pipe.cancelDictation();
        } else {
          pipe.stopDictation();
        }
      } else if (g.shortcutBehavior === 'smart') {
        if (heldMs >= 300) {
          pipe.stopDictation();
        }
      }
    };

    const onBlur = () => {
      monitor.reset();
      comboHeldRef.current = false;
    };

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', onKeyUp, true);
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', onKeyUp, true);
      window.removeEventListener('blur', onBlur);
    };
  }, []);

  // Automatically activate starter model once downloaded
  useEffect(() => {
    if (starterInstalled && settings.selectedModelId !== starterModelId) {
      selectModel(starterModelId);
    }
  }, [selectModel, settings.selectedModelId, starterInstalled, starterModelId]);

  // Watch for a newly captured dictation during this step
  useEffect(() => {
    const newest = dictations[0];
    if (!newest || newest.id === baselineTopIdRef.current) return;
    if (newest.wordCount <= 0) return;
    baselineTopIdRef.current = newest.id;
    onPracticeCapturedRef.current(newest);
    setNoteText((prev) => (prev.trim().length > 0 ? prev : newest.text));
  }, [dictations]);

  const isListening = pipelineState === 'listening';
  const isTranscribing = pipelineState === 'transcribing';
  const formattedShortcut = settings.general.transcribeShortcut.replace(/\s*\+\s*/g, ' + ');

  return (
    <div className="flex flex-col items-center text-center gap-6">
      <div className="flex flex-col items-center gap-3">
        <h1
          className="font-display text-[42px] sm:text-[46px] leading-[1.06] tracking-[-0.025em]"
          style={{ color: 'var(--voca-text)' }}
        >
          Try it{' '}
          <em className="italic" style={{ color: 'var(--voca-teal-text)' }}>
            yourself
          </em>
          .
        </h1>
        <p
          className="text-[15px] max-w-lg leading-relaxed"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          Click inside the note card, hold{' '}
          <span
            className="font-mono-code text-xs px-2 py-0.5 rounded-md"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            {formattedShortcut}
          </span>
          , say something, then let go.
        </p>
      </div>

      {/* Model Readiness Strip if still finishing */}
      {isDownloading && (
        <div
          className="w-full max-w-lg px-4 py-3 rounded-xl flex items-center justify-between gap-4 text-left"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-border)',
          }}
        >
          <span className="text-xs font-medium" style={{ color: 'var(--voca-text)' }}>
            Finishing {targetModel?.name ?? 'starter model'}…
          </span>
          <div className="flex items-center gap-2.5 flex-1 max-w-[180px]">
            <div
              className="w-full h-1.5 rounded-full overflow-hidden"
              style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
            >
              <div
                className="h-full rounded-full transition-all duration-150"
                style={{
                  width: `${downloadProgress}%`,
                  backgroundColor: 'var(--voca-teal)',
                }}
              />
            </div>
            <span
              className="font-mono-code text-xs font-semibold"
              style={{ color: 'var(--voca-teal-text)' }}
            >
              {downloadProgress}%
            </span>
          </div>
        </div>
      )}

      {!isDownloading && !anyInstalled && (
        <div
          className="w-full max-w-lg px-4 py-3 rounded-xl flex items-center justify-between gap-3 text-left"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-border-strong)',
          }}
        >
          <span className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
            No speech model downloaded yet. Download your starter model or skip to finish later.
          </span>
          <button
            type="button"
            onClick={() => downloadModel(starterModelId)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold shrink-0 cursor-pointer"
            style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
          >
            <ArrowDownToLine size={12} />
            <span>Retry Download</span>
          </button>
        </div>
      )}

      {/* Voca-styled Practice Composer Card */}
      <div
        className="w-full max-w-lg rounded-2xl overflow-hidden text-left"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: isListening
            ? '1px solid var(--voca-rose)'
            : practiceEntry
              ? '1px solid var(--voca-state-ready)'
              : '1px solid var(--voca-border)',
          boxShadow: 'var(--voca-shadow-md)',
        }}
      >
        <div
          className="px-4 py-2.5 flex items-center justify-between"
          style={{
            backgroundColor: 'var(--voca-surface-subtle)',
            borderBottom: '1px solid var(--voca-border)',
          }}
        >
          <span className="text-xs font-medium" style={{ color: 'var(--voca-text-muted)' }}>
            Quick Note · Live Dictation Test
          </span>
          {practiceEntry ? (
            <span
              className="inline-flex items-center gap-1 text-xs font-semibold"
              style={{ color: 'var(--voca-state-ready)' }}
            >
              <CheckCircle2 size={13} />
              <span>Captured</span>
            </span>
          ) : (
            <span
              className="text-xs font-mono-code"
              style={{
                color: isListening
                  ? 'var(--voca-rose-text)'
                  : isTranscribing
                    ? 'var(--voca-teal-text)'
                    : 'var(--voca-text-subtle)',
              }}
            >
              {isListening ? 'Listening…' : isTranscribing ? 'Transcribing…' : 'Ready'}
            </span>
          )}
        </div>

        <div className="p-4">
          <textarea
            ref={textareaRef}
            rows={4}
            value={noteText}
            onChange={(e) => setNoteText(e.target.value)}
            placeholder={
              liveTranscript
                ? liveTranscript
                : `Try saying: "Today I want to finish my project notes and send the weekly summary."`
            }
            className="w-full bg-transparent outline-none resize-none text-sm leading-relaxed"
            style={{ color: 'var(--voca-text)' }}
          />
        </div>

        <div
          className="px-4 py-2.5 flex items-center justify-between gap-3"
          style={{ borderTop: '1px solid var(--voca-border)' }}
        >
          <span className="text-xs" style={{ color: 'var(--voca-text-subtle)' }}>
            Text appears right where your cursor is blinking.
          </span>
          <button
            type="button"
            disabled={isDownloading && !anyInstalled}
            onClick={isListening ? stopDictation : startDictation}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer disabled:opacity-50"
            style={{
              backgroundColor: isListening ? 'var(--voca-rose)' : 'var(--voca-teal)',
              color: '#0B0C0F',
            }}
          >
            {isListening ? <Square size={12} /> : <Mic size={12} />}
            <span>{isListening ? 'Stop' : 'Dictate'}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
