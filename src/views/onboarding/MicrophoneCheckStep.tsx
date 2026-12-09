import React, { useCallback, useEffect, useState } from 'react';
import { CheckCircle2, Mic, ShieldAlert } from 'lucide-react';
import { bridge, isTauriRuntime } from '../../lib/bridge';
import { usePipelineStore } from '../../stores/pipelineStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { PermissionStatus } from '../../types/voca';

interface MicrophoneCheckStepProps {
  confirmed: boolean;
  onConfirm: () => void;
}

export const MicrophoneCheckStep: React.FC<MicrophoneCheckStepProps> = ({
  confirmed,
  onConfirm,
}) => {
  const micDevice = useSettingsStore((s) => s.settings.advanced.micDevice);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const audioDevices = usePipelineStore((s) => s.audioDevices);
  const refreshAudioDevices = usePipelineStore((s) => s.refreshAudioDevices);
  const nativeLevels = usePipelineStore((s) => s.audioLevels);

  const [permStatus, setPermStatus] = useState<PermissionStatus | null>(null);
  const [webLevels, setWebLevels] = useState<number[]>(Array(9).fill(0.14));
  const [requestingPerm, setRequestingPerm] = useState(false);

  const isNative = isTauriRuntime();
  const levels = isNative ? nativeLevels : webLevels;
  const peakLevel = levels.reduce((acc, v) => Math.max(acc, v), 0);

  const checkPerms = useCallback(async () => {
    const status = await bridge.getPermissionStatus().catch(() => null);
    if (status) setPermStatus(status);
  }, []);

  useEffect(() => {
    refreshAudioDevices().catch(() => undefined);
    if (isNative) {
      checkPerms();
    }
  }, [checkPerms, isNative, refreshAudioDevices]);

  // Native Tauri mic monitor
  useEffect(() => {
    if (!isNative) return;
    let active = true;
    bridge.startMicMonitor(micDevice).catch(() => undefined);
    return () => {
      if (active) {
        active = false;
        bridge.stopMicMonitor().catch(() => undefined);
      }
    };
  }, [isNative, micDevice]);

  // Web preview fallback microphone analyser
  useEffect(() => {
    if (isNative) return;
    if (!navigator.mediaDevices?.getUserMedia) return;

    let stopped = false;
    let stream: MediaStream | null = null;
    let ctx: AudioContext | null = null;
    let rafId = 0;

    navigator.mediaDevices
      .getUserMedia({ audio: true })
      .then((s) => {
        if (stopped) {
          s.getTracks().forEach((t) => t.stop());
          return;
        }
        stream = s;
        ctx = new AudioContext();
        const source = ctx.createMediaStreamSource(s);
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 64;
        source.connect(analyser);
        const bins = new Uint8Array(analyser.frequencyBinCount);

        const tick = () => {
          if (stopped) return;
          analyser.getByteFrequencyData(bins);
          const next = Array.from({ length: 9 }, (_, i) => {
            const raw = bins[i + 1] ?? 0;
            return Math.min(1, Math.max(0.12, raw / 165));
          });
          setWebLevels(next);
          rafId = window.requestAnimationFrame(tick);
        };
        tick();
      })
      .catch(() => undefined);

    return () => {
      stopped = true;
      if (rafId) window.cancelAnimationFrame(rafId);
      stream?.getTracks().forEach((t) => t.stop());
      ctx?.close().catch(() => undefined);
    };
  }, [isNative, micDevice]);

  const handleRequestMicPerm = async () => {
    setRequestingPerm(true);
    try {
      await bridge.requestMicrophonePermission();
      await checkPerms();
      await refreshAudioDevices();
      bridge.startMicMonitor(micDevice).catch(() => undefined);
    } finally {
      setRequestingPerm(false);
    }
  };

  const needsMicGrant =
    isNative && permStatus !== null && permStatus.microphone !== 'granted';

  return (
    <div className="flex flex-col items-center text-center gap-6">
      <div className="flex flex-col items-center gap-3">
        <h1
          className="font-display text-[42px] sm:text-[46px] leading-[1.06] tracking-[-0.025em]"
          style={{ color: 'var(--voca-text)' }}
        >
          Check your{' '}
          <em className="italic" style={{ color: 'var(--voca-teal-text)' }}>
            microphone
          </em>
          .
        </h1>
        <p
          className="text-[15px] max-w-lg leading-relaxed"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          Built-in and wired microphones capture speech cleanest. Speak a few words to verify
          your input level.
        </p>
      </div>

      {needsMicGrant && permStatus?.microphone === 'denied' && (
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
                Microphone permission needed
              </div>
              <div className="text-xs mt-0.5" style={{ color: 'var(--voca-text-muted)' }}>
                Allow Voca to hear your microphone so live levels and dictation work.
              </div>
            </div>
          </div>
          <button
            type="button"
            onClick={handleRequestMicPerm}
            disabled={requestingPerm}
            className="px-3 py-1.5 rounded-lg text-xs font-semibold shrink-0 cursor-pointer"
            style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
          >
            {requestingPerm ? 'Checking…' : 'Allow Microphone'}
          </button>
        </div>
      )}

      {/* Live 9-bead monitor card */}
      <div
        className="w-full max-w-lg p-6 rounded-2xl flex flex-col items-center gap-5"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
          boxShadow: 'var(--voca-shadow-md)',
        }}
      >
        <div className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
          Do you see the beads move when you speak?
        </div>

        <div
          className="inline-flex items-center gap-3.5 px-4 h-12 rounded-full"
          style={{
            backgroundColor: 'var(--voca-surface-subtle)',
            border: '1px solid var(--voca-border-strong)',
          }}
        >
          <span
            className="w-2.5 h-2.5 rounded-full"
            style={{
              backgroundColor:
                peakLevel > 0.22 ? 'var(--voca-state-listening)' : 'var(--voca-teal)',
            }}
          />
          <svg viewBox="0 0 116 24" width="116" height="24" aria-hidden="true">
            {levels.slice(0, 9).map((level, idx) => {
              const clamped = Math.min(1, Math.max(0.08, level));
              const h = 4 + clamped * 16;
              const y = 12 - h / 2;
              return (
                <rect
                  key={idx}
                  x={2 + idx * 13}
                  y={y}
                  width={4.5}
                  height={h}
                  rx={2.25}
                  fill={peakLevel > 0.22 ? 'var(--voca-teal)' : 'var(--voca-text-muted)'}
                />
              );
            })}
          </svg>
        </div>

        <div className="w-full flex flex-wrap items-center justify-between gap-3 pt-2">
          <div className="flex items-center gap-2 flex-1 min-w-[200px]">
            <Mic size={14} style={{ color: 'var(--voca-text-subtle)' }} />
            <select
              value={micDevice}
              onChange={(e) => {
                const nextDev = e.target.value;
                updateSettings((prev) => ({
                  ...prev,
                  advanced: { ...prev.advanced, micDevice: nextDev },
                }));
              }}
              aria-label="Change microphone"
              className="w-full px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              {audioDevices.map((dev) => (
                <option key={dev} value={dev}>
                  {dev}
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            onClick={onConfirm}
            className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-semibold cursor-pointer transition-colors"
            style={{
              backgroundColor: confirmed ? 'rgba(52, 211, 153, 0.16)' : 'var(--voca-teal)',
              color: confirmed ? 'var(--voca-state-ready)' : '#0B0C0F',
              border: confirmed ? '1px solid var(--voca-state-ready)' : 'none',
            }}
          >
            {confirmed && <CheckCircle2 size={13} />}
            <span>{confirmed ? 'Microphone verified' : 'Yes, looks good'}</span>
          </button>
        </div>
      </div>
    </div>
  );
};
