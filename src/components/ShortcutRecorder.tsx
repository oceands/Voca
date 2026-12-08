import React, { useEffect, useRef, useState } from 'react';
import { Keyboard, RotateCcw } from 'lucide-react';
import { bridge, isTauriRuntime } from '../lib/bridge';
import { createDomShortcutSession, isMacPlatform } from '../lib/shortcutCapture';

interface ShortcutRecorderProps {
  value: string;
  defaultValue: string;
  onChange: (next: string) => void;
}

export const ShortcutRecorder: React.FC<ShortcutRecorderProps> = ({
  value,
  defaultValue,
  onChange,
}) => {
  const [recording, setRecording] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const wrapperRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!recording) {
      setPreview(null);
      return;
    }

    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }

    let active = true;
    let committed = false;
    let startedNative = false;
    const unlisteners: Array<() => void> = [];

    const commitCombo = (combo: string) => {
      if (!active || committed || !combo) return;
      committed = true;
      onChangeRef.current(combo);
      setRecording(false);
      setPreview(null);
    };

    const domSession = createDomShortcutSession(isMacPlatform());

    const handleKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (!active || committed) return;
      const res = domSession.handleKeyDown(e);
      if (res.preview) setPreview(res.preview);
    };

    const handleKeyUp = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (!active || committed) return;
      const res = domSession.handleKeyUp(e);
      if (res.commit) commitCombo(res.commit);
    };

    window.addEventListener('keydown', handleKeyDown, true);
    window.addEventListener('keyup', handleKeyUp, true);

    const handleOutsideMouseDown = (e: MouseEvent) => {
      if (wrapperRef.current && !wrapperRef.current.contains(e.target as Node)) {
        setRecording(false);
        setPreview(null);
      }
    };
    document.addEventListener('mousedown', handleOutsideMouseDown, true);

    if (isTauriRuntime()) {
      (async () => {
        const uPreview = await bridge.listenEvent<string>(
          'voca://shortcut-recording-preview',
          (combo) => {
            if (active && !committed && combo) setPreview(combo);
          }
        );
        if (!active) {
          uPreview();
          return;
        }
        unlisteners.push(uPreview);

        const uRecorded = await bridge.listenEvent<string>(
          'voca://shortcut-recorded',
          (combo) => {
            if (!active) return;
            commitCombo(combo);
          }
        );
        if (!active) {
          uRecorded();
          unlisteners.forEach((fn) => fn());
          return;
        }
        unlisteners.push(uRecorded);

        if (active) {
          startedNative = true;
          await bridge.startShortcutRecording().catch(() => {
            startedNative = false;
          });
        }
      })();
    }

    return () => {
      active = false;
      window.removeEventListener('keydown', handleKeyDown, true);
      window.removeEventListener('keyup', handleKeyUp, true);
      document.removeEventListener('mousedown', handleOutsideMouseDown, true);
      unlisteners.forEach((fn) => fn());
      if (startedNative) {
        bridge.stopShortcutRecording().catch(() => undefined);
      }
    };
  }, [recording]);

  const toggleRecording = () => {
    setRecording((prev) => !prev);
  };

  return (
    <div ref={wrapperRef} className="flex items-center gap-2">
      <div
        role="button"
        tabIndex={-1}
        data-shortcut-recorder="true"
        onClick={toggleRecording}
        className="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg font-mono-code text-xs font-medium cursor-pointer select-none transition-colors"
        style={{
          backgroundColor: recording ? 'var(--voca-teal-soft)' : 'var(--voca-surface-subtle)',
          color: recording ? 'var(--voca-teal-text)' : 'var(--voca-text)',
          border: recording
            ? '1px solid var(--voca-teal)'
            : '1px solid var(--voca-border-strong)',
        }}
      >
        <Keyboard size={13} />
        <span>{recording ? (preview ? `${preview}…` : 'Press keys…') : value}</span>
      </div>

      {value !== defaultValue && (
        <button
          type="button"
          onClick={() => onChangeRef.current(defaultValue)}
          title={`Reset to ${defaultValue}`}
          className="p-1.5 rounded-lg cursor-pointer transition-colors"
          style={{
            backgroundColor: 'var(--voca-surface-subtle)',
            color: 'var(--voca-text-muted)',
            border: '1px solid var(--voca-border)',
          }}
        >
          <RotateCcw size={13} />
        </button>
      )}
    </div>
  );
};
