import React, { useCallback, useEffect, useState } from 'react';
import { RefreshCw, ShieldAlert } from 'lucide-react';
import { bridge, isTauriRuntime } from '../lib/bridge';
import type { PermissionStatus } from '../types/voca';

export const PermissionBanner: React.FC = () => {
  const [status, setStatus] = useState<PermissionStatus | null>(null);
  const [checking, setChecking] = useState(false);

  const refreshStatus = useCallback(async () => {
    if (!isTauriRuntime()) return;
    setChecking(true);
    try {
      const next = await bridge.getPermissionStatus();
      setStatus(next);
    } catch {
      // Ignore permission query errors in unsupported contexts
    } finally {
      setChecking(false);
    }
  }, []);

  useEffect(() => {
    refreshStatus();
  }, [refreshStatus]);

  if (!isTauriRuntime() || !status) return null;

  const needsAccessibility = status.accessibility === 'denied';
  const needsMicrophone =
    status.microphone === 'denied' ||
    (status.accessibility !== 'notApplicable' && status.microphone === 'unknown');
  if (!needsAccessibility && !needsMicrophone) return null;

  return (
    <div
      role="alert"
      className="mb-5 px-4 py-3 rounded-xl flex flex-wrap items-center justify-between gap-3 text-xs"
      style={{
        backgroundColor: 'var(--voca-rose-soft)',
        color: 'var(--voca-rose-text)',
        border: '1px solid var(--voca-rose)',
      }}
    >
      <div className="flex items-center gap-2.5 min-w-0">
        <ShieldAlert size={15} className="shrink-0" />
        <span className="font-medium leading-relaxed">
          {needsAccessibility && needsMicrophone
            ? 'macOS Accessibility and Microphone permissions are required for global shortcuts and voice capture.'
            : needsAccessibility
              ? 'macOS Accessibility permission is required so Voca can listen for your global dictation shortcut.'
              : status.microphone === 'denied'
                ? 'Microphone access is denied. Enable Voca in System Settings > Privacy & Security > Microphone.'
                : 'Microphone permission is needed to record speech locally on your Mac.'}
        </span>
      </div>

      <div className="flex flex-wrap items-center gap-2 shrink-0">
        {needsAccessibility && (
          <button
            type="button"
            onClick={() => bridge.openAccessibilitySettings().catch(() => undefined)}
            className="px-2.5 py-1 rounded-lg font-semibold cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            Open Accessibility Settings
          </button>
        )}
        {needsMicrophone && (
          <button
            type="button"
            onClick={() => {
              bridge
                .requestMicrophonePermission()
                .then(() => refreshStatus())
                .catch(() => undefined);
            }}
            className="px-2.5 py-1 rounded-lg font-semibold cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            {status.microphone === 'denied' ? 'Open Microphone Settings' : 'Allow Microphone'}
          </button>
        )}
        <button
          type="button"
          onClick={refreshStatus}
          disabled={checking}
          className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg font-semibold cursor-pointer disabled:opacity-50"
          style={{
            backgroundColor: 'var(--voca-teal)',
            color: '#0B0C0F',
          }}
        >
          <RefreshCw size={12} className={checking ? 'animate-spin' : ''} />
          <span>Re-check Permissions</span>
        </button>
      </div>
    </div>
  );
};
