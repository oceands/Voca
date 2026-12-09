import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { CheckCircle2, ShieldAlert } from 'lucide-react';
import { ShortcutRecorder } from '../../components/ShortcutRecorder';
import { bridge, isTauriRuntime } from '../../lib/bridge';
import {
  createDomKeyMonitor,
  isMacPlatform,
  isShortcutTokenHeld,
  matchesShortcutCombo,
} from '../../lib/shortcutCapture';
import { useSettingsStore } from '../../stores/settingsStore';
import type { PermissionStatus, ShortcutBehavior } from '../../types/voca';

interface ShortcutCheckStepProps {
  verified: boolean;
  onVerified: () => void;
}

const BEHAVIOR_OPTIONS: { value: ShortcutBehavior; label: string }[] = [
  { value: 'smart', label: 'Smart (Hold or Tap)' },
  { value: 'hold', label: 'Hold only' },
  { value: 'toggle', label: 'Toggle only' },
];

export const ShortcutCheckStep: React.FC<ShortcutCheckStepProps> = ({
  verified,
  onVerified,
}) => {
  const settings = useSettingsStore((s) => s.settings);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const g = settings.general;

  const [pressedKeys, setPressedKeys] = useState<string[]>([]);
  const [permStatus, setPermStatus] = useState<PermissionStatus | null>(null);
  const onVerifiedRef = useRef(onVerified);
  onVerifiedRef.current = onVerified;
  const shortcutRef = useRef(g.transcribeShortcut);
  shortcutRef.current = g.transcribeShortcut;

  const isNative = isTauriRuntime();
  const shortcutTokens = useMemo(
    () =>
      g.transcribeShortcut
        .split('+')
        .map((s) => s.trim())
        .filter(Boolean),
    [g.transcribeShortcut]
  );

  const checkPerms = useCallback(async () => {
    const status = await bridge.getPermissionStatus().catch(() => null);
    if (status) setPermStatus(status);
  }, []);

  useEffect(() => {
    if (isNative) {
      checkPerms();
    }
  }, [checkPerms, isNative]);

  // Native global key monitor (works even when app loses focus)
  useEffect(() => {
    if (!isNative) return;
    let active = true;
    let unlisten: (() => void) | null = null;

    (async () => {
      unlisten = await bridge.onShortcutKeyMonitor((ev) => {
        if (!active) return;
        setPressedKeys(ev.pressedKeys);
        if (ev.matched) {
          onVerifiedRef.current();
        }
      });
      if (!active) {
        unlisten();
        return;
      }
      bridge.setShortcutKeyMonitor(true).catch(() => undefined);
    })();

    return () => {
      active = false;
      unlisten?.();
      bridge.setShortcutKeyMonitor(false).catch(() => undefined);
    };
  }, [isNative]);

  // Capture-phase in-window DOM key monitor (ensures immediate animation when window is focused)
  useEffect(() => {
    const monitor = createDomKeyMonitor(isMacPlatform());

    const isRecorderActive = () =>
      Boolean(document.querySelector('[data-shortcut-recorder-active="true"]'));

    const onKeyDown = (e: KeyboardEvent) => {
      if (isRecorderActive()) return;
      const held = monitor.handleKeyDown(e);
      setPressedKeys(held);
      if (matchesShortcutCombo(shortcutRef.current, held)) {
        e.preventDefault();
        onVerifiedRef.current();
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      if (isRecorderActive()) return;
      const held = monitor.handleKeyUp(e);
      setPressedKeys(held);
    };

    const onBlur = () => {
      setPressedKeys(monitor.reset());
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

  const needsAccessibility =
    isNative && permStatus !== null && permStatus.accessibility === 'denied';

  return (
    <div className="flex flex-col items-center text-center gap-6">
      <div className="flex flex-col items-center gap-3">
        <h1
          className="font-display text-[42px] sm:text-[46px] leading-[1.06] tracking-[-0.025em]"
          style={{ color: 'var(--voca-text)' }}
        >
          Test your{' '}
          <em className="italic" style={{ color: 'var(--voca-teal-text)' }}>
            shortcut
          </em>
          .
        </h1>
        <p
          className="text-[15px] max-w-lg leading-relaxed"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          Hold your dictation shortcut anywhere to capture speech. Press the keys below to verify
          everything responds.
        </p>
      </div>

      {needsAccessibility && (
        <div
          className="w-full max-w-lg px-4 py-3.5 rounded-2xl flex items-center justify-between gap-3 text-left"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-rose)',
          }}
        >
          <div className="flex items-start gap-2.5 min-w-0">
            <ShieldAlert size={16} className="mt-0.5 shrink-0" style={{ color: 'var(--voca-rose-text)' }} />
            <div>
              <div className="text-xs font-semibold" style={{ color: 'var(--voca-text)' }}>
                Accessibility permission needed on macOS
              </div>
              <div className="text-xs mt-0.5" style={{ color: 'var(--voca-text-muted)' }}>
                Enable Voca under Privacy &amp; Security → Accessibility for global hotkeys and pasting.
              </div>
            </div>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => bridge.openAccessibilitySettings().catch(() => undefined)}
              className="px-2.5 py-1.5 rounded-lg text-xs font-semibold cursor-pointer"
              style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
            >
              Open Settings
            </button>
            <button
              type="button"
              onClick={checkPerms}
              className="px-2.5 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              Re-check
            </button>
          </div>
        </div>
      )}

      {/* Key Cap Live Monitor Card */}
      <div
        className="w-full max-w-lg p-6 rounded-2xl flex flex-col items-center gap-5"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
          boxShadow: 'var(--voca-shadow-md)',
        }}
      >
        <div className="flex flex-wrap items-center justify-center gap-2.5 py-2">
          {shortcutTokens.map((token, idx) => {
            const lit = isShortcutTokenHeld(token, pressedKeys);
            return (
              <React.Fragment key={`${token}-${idx}`}>
                {idx > 0 && (
                  <span className="text-sm font-mono-code" style={{ color: 'var(--voca-text-subtle)' }}>
                    +
                  </span>
                )}
                <span
                  className="min-w-[68px] px-4 py-3 rounded-xl font-mono-code text-sm font-semibold transition-all duration-100 select-none"
                  style={{
                    backgroundColor: lit ? 'var(--voca-teal)' : 'var(--voca-surface-subtle)',
                    color: lit ? '#0B0C0F' : 'var(--voca-text)',
                    border: lit
                      ? '1px solid var(--voca-teal)'
                      : '1px solid var(--voca-border-strong)',
                    boxShadow: lit ? '0 0 18px rgba(0, 212, 180, 0.42)' : 'none',
                    transform: lit ? 'scale(1.04)' : 'scale(1)',
                  }}
                >
                  {token}
                </span>
              </React.Fragment>
            );
          })}
        </div>

        <div className="flex items-center justify-center min-h-[24px]">
          {verified ? (
            <span
              className="inline-flex items-center gap-1.5 text-xs font-semibold px-3 py-1 rounded-full"
              style={{
                backgroundColor: 'rgba(52, 211, 153, 0.16)',
                color: 'var(--voca-state-ready)',
              }}
            >
              <CheckCircle2 size={14} />
              <span>Shortcut verified</span>
            </span>
          ) : (
            <span className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              {needsAccessibility
                ? 'Grant Accessibility above, or skip and configure anytime in General.'
                : 'Press your shortcut keys together to test.'}
            </span>
          )}
        </div>

        <div
          className="w-full pt-4 flex flex-wrap items-center justify-between gap-3"
          style={{ borderTop: '1px solid var(--voca-border)' }}
        >
          <div className="flex items-center gap-2">
            <span className="text-xs font-medium" style={{ color: 'var(--voca-text-muted)' }}>
              Change shortcut:
            </span>
            <ShortcutRecorder
              value={g.transcribeShortcut}
              defaultValue="Ctrl+Shift+Space"
              onChange={(next) =>
                updateSettings((prev) => ({
                  ...prev,
                  general: { ...prev.general, transcribeShortcut: next },
                }))
              }
            />
          </div>

          <div
            className="inline-flex rounded-xl p-1 gap-1"
            style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
          >
            {BEHAVIOR_OPTIONS.map((opt) => {
              const active = g.shortcutBehavior === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() =>
                    updateSettings((prev) => ({
                      ...prev,
                      general: { ...prev.general, shortcutBehavior: opt.value },
                    }))
                  }
                  className="px-2.5 py-1 rounded-lg text-[11px] font-medium cursor-pointer transition-colors"
                  style={{
                    backgroundColor: active ? 'var(--voca-surface)' : 'transparent',
                    color: active ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                    border: active
                      ? '1px solid var(--voca-border-strong)'
                      : '1px solid transparent',
                  }}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
};
