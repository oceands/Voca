import React, { useEffect, useRef, useState } from 'react';
import { Mic, X } from 'lucide-react';
import type { OverlayPosition, PipelineState, StreamTextPayload } from '../types/voca';

interface DictationPillProps {
  visible: boolean;
  pipelineState: PipelineState;
  audioLevels: number[];
  position: OverlayPosition;
  shortcut?: string;
  onStartDictation?: () => void;
  onDismiss: () => void;
  streamText?: StreamTextPayload;
  standalone?: boolean;
  onContentSizeChange?: (width: number, height: number) => void;
}

const POSITION_CLASSES: Record<OverlayPosition, string> = {
  'bottom-center': 'left-1/2 bottom-6 -translate-x-1/2',
  'top-center': 'left-1/2 top-6 -translate-x-1/2',
  'bottom-right': 'right-6 bottom-6',
  'bottom-left': 'left-6 bottom-6',
  'near-cursor': 'left-1/2 bottom-6 -translate-x-1/2',
  hidden: 'hidden',
};

function formatShortcutForPill(raw?: string): string {
  const trimmed = (raw ?? 'Ctrl+Shift+Space').trim();
  if (!trimmed) return 'Ctrl + Shift + Space';
  return trimmed.replace(/\s*\+\s*/g, ' + ');
}

export const DictationPill: React.FC<DictationPillProps> = ({
  visible,
  pipelineState,
  audioLevels,
  position,
  shortcut,
  onStartDictation,
  onDismiss,
  streamText,
  standalone = false,
  onContentSizeChange,
}) => {
  const cardRef = useRef<HTMLDivElement | null>(null);
  const idleDockRef = useRef<HTMLDivElement | null>(null);
  const textScrollRef = useRef<HTMLDivElement | null>(null);
  const leaveTimerRef = useRef<number | null>(null);

  const [hovered, setHovered] = useState(false);

  const isIdle = pipelineState === 'idle';
  const committed = streamText?.committed ?? '';
  const tentative = streamText?.tentative ?? '';
  const hasLiveText = Boolean(committed.trim() || tentative.trim());
  const formattedShortcut = formatShortcutForPill(shortcut);

  useEffect(() => {
    if (!isIdle) {
      if (leaveTimerRef.current !== null) {
        window.clearTimeout(leaveTimerRef.current);
        leaveTimerRef.current = null;
      }
      setHovered(false);
    }
  }, [isIdle]);

  useEffect(() => {
    return () => {
      if (leaveTimerRef.current !== null) {
        window.clearTimeout(leaveTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    const el = textScrollRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [committed, tentative]);

  useEffect(() => {
    if (!standalone || !onContentSizeChange || !isIdle) return;
    if (!hovered) {
      onContentSizeChange(84, 26);
      return;
    }
    const rafId = window.requestAnimationFrame(() => {
      const node = idleDockRef.current;
      if (node) {
        const rect = node.getBoundingClientRect();
        const w = Math.max(196, Math.min(360, Math.ceil(rect.width) + 24));
        const h = Math.max(92, Math.ceil(rect.height) + 16);
        onContentSizeChange(w, h);
      } else {
        onContentSizeChange(220, 92);
      }
    });
    return () => window.cancelAnimationFrame(rafId);
  }, [standalone, onContentSizeChange, isIdle, hovered, formattedShortcut]);

  useEffect(() => {
    if (!standalone || !onContentSizeChange || isIdle || !cardRef.current) return;
    const node = cardRef.current;
    const reportSize = () => {
      const rect = node.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        onContentSizeChange(Math.ceil(rect.width) + 24, Math.ceil(rect.height) + 24);
      }
    };
    reportSize();
    if (typeof ResizeObserver !== 'undefined') {
      const observer = new ResizeObserver(reportSize);
      observer.observe(node);
      return () => observer.disconnect();
    }
    return undefined;
  }, [standalone, onContentSizeChange, isIdle, hasLiveText]);

  if (!visible || position === 'hidden') return null;

  const handleMouseEnter = () => {
    if (leaveTimerRef.current !== null) {
      window.clearTimeout(leaveTimerRef.current);
      leaveTimerRef.current = null;
    }
    setHovered(true);
  };

  const handleMouseLeave = () => {
    if (leaveTimerRef.current !== null) {
      window.clearTimeout(leaveTimerRef.current);
    }
    leaveTimerRef.current = window.setTimeout(() => {
      setHovered(false);
    }, 120);
  };

  if (isIdle) {
    const isTopAnchored = position === 'top-center';
    const idleContainerClass = standalone
      ? `flex flex-col items-center ${isTopAnchored ? 'justify-start pt-1' : 'justify-end pb-1'} w-full h-full`
      : `fixed z-50 transition-all duration-150 ${POSITION_CLASSES[position]}`;

    return (
      <div
        className={idleContainerClass}
        onMouseEnter={handleMouseEnter}
        onMouseLeave={handleMouseLeave}
        aria-label="Dictation trigger"
      >
        {!hovered ? (
          <button
            type="button"
            onClick={onStartDictation}
            aria-label={`Start dictation (${formattedShortcut})`}
            title={`Dictate ${formattedShortcut}`}
            className="w-11 h-[7px] rounded-full cursor-pointer transition-all duration-150"
            style={{
              backgroundColor: 'rgba(116, 120, 130, 0.78)',
              border: '1px solid rgba(255, 255, 255, 0.22)',
              boxShadow: '0 1px 4px rgba(0, 0, 0, 0.28)',
            }}
          />
        ) : (
          <div
            ref={idleDockRef}
            className={`flex ${isTopAnchored ? 'flex-col-reverse' : 'flex-col'} items-center gap-2`}
          >
            <div
              className="px-3.5 py-1.5 rounded-full text-xs whitespace-nowrap select-none"
              style={{
                backgroundColor: '#0B0C0F',
                color: '#D0D4DC',
                border: '1px solid rgba(255, 255, 255, 0.12)',
                boxShadow: '0 6px 20px rgba(0, 0, 0, 0.35)',
              }}
            >
              <span>Dictate </span>
              <strong className="font-semibold text-white">{formattedShortcut}</strong>
            </div>

            <button
              type="button"
              onClick={onStartDictation}
              aria-label={`Start dictation (${formattedShortcut})`}
              className="w-[54px] h-[34px] rounded-full flex items-center justify-center cursor-pointer transition-transform duration-150 hover:scale-105 active:scale-95"
              style={{
                backgroundColor: '#202227',
                color: '#FFFFFF',
                border: '1px solid rgba(255, 255, 255, 0.14)',
                boxShadow: '0 4px 14px rgba(0, 0, 0, 0.32)',
              }}
            >
              <Mic size={16} strokeWidth={2.2} />
            </button>
          </div>
        )}
      </div>
    );
  }

  const accentColor =
    pipelineState === 'listening'
      ? 'var(--voca-state-listening)'
      : pipelineState === 'transcribing'
        ? 'var(--voca-state-transcribing)'
        : pipelineState === 'ready'
          ? 'var(--voca-state-ready)'
          : 'var(--voca-text-muted)';

  const ringBg =
    pipelineState === 'listening'
      ? 'var(--voca-rose-soft)'
      : pipelineState === 'transcribing'
        ? 'var(--voca-teal-soft)'
        : pipelineState === 'ready'
          ? 'rgba(52, 211, 153, 0.16)'
          : 'var(--voca-surface-subtle)';

  const containerClass = standalone
    ? 'flex items-center justify-center w-full h-full p-2.5'
    : `fixed z-50 transition-all duration-200 ${POSITION_CLASSES[position]}`;

  const cardWidthClass = standalone
    ? 'w-[520px] max-w-[560px]'
    : 'w-[min(520px,calc(100vw-32px))] max-w-[520px]';

  return (
    <div className={containerClass} role="status" aria-live="polite" aria-label="Dictation overlay">
      <div
        ref={cardRef}
        className={`inline-flex items-center justify-between transition-all duration-200 ${
          hasLiveText
            ? `gap-3 px-3 py-2.5 rounded-[22px] ${cardWidthClass}`
            : 'gap-4 px-2.5 h-10 rounded-full'
        }`}
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border-strong)',
          boxShadow: 'var(--voca-shadow-md)',
        }}
      >
        <div
          className="w-[26px] h-[26px] rounded-full flex items-center justify-center shrink-0"
          style={{ backgroundColor: ringBg }}
        >
          <span
            className="w-2 h-2 rounded-full transition-transform duration-150"
            style={{
              backgroundColor: accentColor,
              transform: pipelineState === 'listening' ? 'scale(1.12)' : 'scale(1)',
            }}
          />
        </div>

        {hasLiveText ? (
          <div className="flex-1 min-w-0 flex items-center gap-2.5">
            <svg viewBox="0 0 44 20" width="44" height="20" className="shrink-0" aria-hidden="true">
              {audioLevels.slice(0, 5).map((level, idx) => {
                const h =
                  pipelineState === 'listening'
                    ? 3.5 + level * 12.5
                    : pipelineState === 'transcribing'
                      ? 5.5 + ((idx % 3) * 2.2)
                      : 3.5;
                const y = 10 - h / 2;
                return (
                  <rect
                    key={idx}
                    x={1.5 + idx * 9}
                    y={y}
                    width={3}
                    height={h}
                    rx={1.5}
                    fill={accentColor}
                  />
                );
              })}
            </svg>
            <div
              ref={textScrollRef}
              className="min-w-0 flex-1 text-[13px] leading-[1.4] whitespace-pre-wrap break-words text-left max-h-[156px] overflow-y-auto"
            >
              <span style={{ color: 'var(--voca-text)' }}>{committed}</span>
              {tentative && (
                <span style={{ color: 'var(--voca-text-subtle)' }}>{tentative}</span>
              )}
            </div>
          </div>
        ) : (
          <svg viewBox="0 0 88 20" width="88" height="20" aria-hidden="true">
            {audioLevels.slice(0, 9).map((level, idx) => {
              const h =
                pipelineState === 'listening'
                  ? 3.5 + level * 12.5
                  : pipelineState === 'transcribing'
                    ? 5.5 + ((idx % 3) * 2.2)
                    : 3.5;
              const y = 10 - h / 2;
              return (
                <rect
                  key={idx}
                  x={2.25 + idx * 10}
                  y={y}
                  width={3.5}
                  height={h}
                  rx={1.75}
                  fill={accentColor}
                />
              );
            })}
          </svg>
        )}

        <button
          type="button"
          onClick={onDismiss}
          aria-label="Cancel dictation"
          className="w-[26px] h-[26px] rounded-full flex items-center justify-center shrink-0 cursor-pointer transition-colors"
          style={{
            backgroundColor: 'var(--voca-surface-subtle)',
            color: 'var(--voca-text-muted)',
          }}
        >
          <X size={13} strokeWidth={2} />
        </button>
      </div>
    </div>
  );
};
