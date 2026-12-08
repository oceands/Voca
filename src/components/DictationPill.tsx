import React, { useEffect, useRef } from 'react';
import { X } from 'lucide-react';
import type { OverlayPosition, PipelineState, StreamTextPayload } from '../types/voca';

interface DictationPillProps {
  visible: boolean;
  pipelineState: PipelineState;
  audioLevels: number[];
  position: OverlayPosition;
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
  'near-cursor': 'left-1/2 bottom-20 -translate-x-1/2',
  hidden: 'hidden',
};

export const DictationPill: React.FC<DictationPillProps> = ({
  visible,
  pipelineState,
  audioLevels,
  position,
  onDismiss,
  streamText,
  standalone = false,
  onContentSizeChange,
}) => {
  const cardRef = useRef<HTMLDivElement | null>(null);
  const textScrollRef = useRef<HTMLDivElement | null>(null);

  const committed = streamText?.committed ?? '';
  const tentative = streamText?.tentative ?? '';
  const hasLiveText = Boolean(committed.trim() || tentative.trim());

  useEffect(() => {
    const el = textScrollRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [committed, tentative]);

  useEffect(() => {
    if (!standalone || !onContentSizeChange || !cardRef.current) return;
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
  }, [standalone, onContentSizeChange, hasLiveText]);

  if (!visible || position === 'hidden') return null;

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
