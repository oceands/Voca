import React, { useState } from 'react';
import {
  Download,
  FolderOpen,
  Loader2,
  Monitor,
  Moon,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sun,
  Trash2,
} from 'lucide-react';
import { AcousticBlossomLogo } from '../components/AcousticBlossomLogo';
import { SectionPanel, SettingRow } from '../components/SettingsPrimitives';
import { bridge } from '../lib/bridge';
import { SORTED_LANGUAGES } from '../data/languages';
import { useHistoryStore } from '../stores/historyStore';
import { useSettingsStore } from '../stores/settingsStore';
import type { ThemeMode, UpdateCheckResult } from '../types/voca';

const THEME_OPTIONS: {
  value: ThemeMode;
  label: string;
  icon: React.ComponentType<{ size?: number }>;
}[] = [
  { value: 'obsidian', label: 'Obsidian', icon: Moon },
  { value: 'pearl', label: 'Pearl', icon: Sun },
  { value: 'system', label: 'System', icon: Monitor },
];

export const AboutView: React.FC = () => {
  const settings = useSettingsStore((s) => s.settings);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const resetOnboarding = useSettingsStore((s) => s.resetOnboarding);
  const appPaths = useSettingsStore((s) => s.appPaths);
  const showToast = useSettingsStore((s) => s.showToast);
  const dictations = useHistoryStore((s) => s.dictations);
  const clearDictations = useHistoryStore((s) => s.clearDictations);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);

  const handleCheckForUpdates = async () => {
    setCheckingUpdate(true);
    try {
      const res = await bridge.checkForUpdates();
      setUpdateResult(res);
    } catch (err) {
      setUpdateResult({
        status: 'error',
        currentVersion: appPaths?.version ?? '1.0.1',
        latestVersion: null,
        notes: null,
        message: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    setInstallingUpdate(true);
    try {
      const res = await bridge.installUpdate();
      setUpdateResult(res);
    } catch (err) {
      setUpdateResult({
        status: 'error',
        currentVersion: appPaths?.version ?? '1.0.1',
        latestVersion: updateResult?.latestVersion ?? null,
        notes: updateResult?.notes ?? null,
        message: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setInstallingUpdate(false);
    }
  };

  const handleOpenFolder = async () => {
    const opened = await bridge.openDataDir();
    if (!opened) {
      showToast('Native folder open runs inside the Tauri desktop app');
    }
  };

  const handleExportDictations = () => {
    const payload = JSON.stringify(dictations, null, 2);
    const blob = new Blob([payload], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `voca-dictations-${new Date().toISOString().slice(0, 10)}.json`;
    a.click();
    URL.revokeObjectURL(url);
    showToast('Exported dictations JSON');
  };

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1
          className="font-display text-4xl leading-tight tracking-[-0.02em]"
          style={{ color: 'var(--voca-text)' }}
        >
          About
        </h1>
        <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
          Application version, appearance preferences, and local data storage details.
        </p>
      </div>

      {/* App Identity & Version Card */}
      <div
        className="p-6 rounded-2xl flex flex-wrap items-center justify-between gap-4"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
        }}
      >
        <div className="flex items-center gap-4">
          <AcousticBlossomLogo size={60} animated />
          <div>
            <div className="flex items-center gap-2.5">
              <span
                className="font-display text-3xl leading-none"
                style={{ color: 'var(--voca-text)' }}
              >
                Voca
              </span>
              <span
                className="font-mono-code text-xs px-2.5 py-0.5 rounded-full"
                style={{
                  backgroundColor: 'var(--voca-teal-soft)',
                  color: 'var(--voca-teal-text)',
                }}
              >
                v{appPaths?.version ?? '1.0.1'} (V1)
              </span>
            </div>
            <p className="text-xs mt-1.5" style={{ color: 'var(--voca-text-muted)' }}>
              Open-source local voice dictation
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={resetOnboarding}
            className="inline-flex items-center gap-1.5 text-xs font-medium px-3 py-1.5 rounded-full cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <RotateCcw size={13} style={{ color: 'var(--voca-teal-text)' }} />
            <span>Run Setup Again</span>
          </button>

          <span
            className="inline-flex items-center gap-1.5 text-xs px-3 py-1.5 rounded-full"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
              border: '1px solid var(--voca-border)',
            }}
          >
            <ShieldCheck size={14} style={{ color: 'var(--voca-teal-text)' }} />
            <span>100% Local-First</span>
          </span>
        </div>
      </div>

      {/* Software Updates */}
      <SectionPanel
        title="Software Updates"
        description="Check for a newer version, then install it when you’re ready."
        rightSlot={
          <div className="flex items-center gap-2">
            {updateResult?.status === 'available' && (
              <button
                type="button"
                onClick={handleInstallUpdate}
                disabled={installingUpdate || checkingUpdate}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer disabled:opacity-50"
                style={{
                  backgroundColor: 'var(--voca-teal)',
                  color: 'white',
                  border: '1px solid var(--voca-teal)',
                }}
              >
                {installingUpdate ? (
                  <Loader2 size={13} className="animate-spin" />
                ) : (
                  <Download size={13} />
                )}
                <span>{installingUpdate ? 'Installing…' : 'Install & Restart'}</span>
              </button>
            )}
            <button
              type="button"
              onClick={handleCheckForUpdates}
              disabled={checkingUpdate || installingUpdate}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer disabled:opacity-50"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              {checkingUpdate ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                <RefreshCw size={13} />
              )}
              <span>{checkingUpdate ? 'Checking…' : 'Check for Updates'}</span>
            </button>
          </div>
        }
      >
        <SettingRow
          label="Installed version"
          description={
            updateResult
              ? updateResult.message
              : 'Updates are checked when you click Check for Updates.'
          }
        >
          <span
            className="font-mono-code text-xs px-2.5 py-1 rounded-full"
            style={{
              backgroundColor:
                updateResult?.status === 'available'
                  ? 'var(--voca-teal-soft)'
                  : updateResult?.status === 'error'
                    ? 'var(--voca-rose-soft)'
                    : 'var(--voca-surface-subtle)',
              color:
                updateResult?.status === 'available'
                  ? 'var(--voca-teal-text)'
                  : updateResult?.status === 'error'
                    ? 'var(--voca-rose-text)'
                    : 'var(--voca-text-muted)',
              border: '1px solid var(--voca-border)',
            }}
          >
            {updateResult
              ? updateResult.status === 'available' && updateResult.latestVersion
                ? `v${updateResult.latestVersion} available`
                : updateResult.status === 'upToDate'
                  ? 'Up to date'
                  : updateResult.status === 'unconfigured'
                    ? 'Updates unavailable'
                    : updateResult.status === 'installed'
                      ? 'Installed'
                    : 'Check failed'
              : `v${appPaths?.version ?? '1.0.1'}`}
          </span>
        </SettingRow>
      </SectionPanel>

      {/* Appearance & Application Language */}
      <SectionPanel
        title="Appearance &amp; Language"
        description="Personalize Voca's look and interface language."
      >
        <SettingRow
          label="Theme"
          description="Choose dark, light, or follow your system setting."
        >
          <div
            className="inline-flex rounded-xl p-1 gap-1"
            style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
          >
            {THEME_OPTIONS.map((opt) => {
              const Icon = opt.icon;
              const active = settings.appearance.theme === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() =>
                    updateSettings((prev) => ({
                      ...prev,
                      appearance: { ...prev.appearance, theme: opt.value },
                    }))
                  }
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap cursor-pointer transition-colors"
                  style={{
                    backgroundColor: active ? 'var(--voca-surface)' : 'transparent',
                    color: active ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                    border: active
                      ? '1px solid var(--voca-border-strong)'
                      : '1px solid transparent',
                  }}
                >
                  <Icon size={13} />
                  <span>{opt.label}</span>
                </button>
              );
            })}
          </div>
        </SettingRow>

        <SettingRow
          label="Interface language"
          description="Display language used across menus and settings."
        >
          <select
            value={settings.appearance.appLanguage}
            onChange={(e) =>
              updateSettings((prev) => ({
                ...prev,
                appearance: { ...prev.appearance, appLanguage: e.target.value },
              }))
            }
            className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            {SORTED_LANGUAGES.map(({ code, meta }) => (
              <option key={code} value={meta.name}>
                {meta.name} ({meta.nativeName})
              </option>
            ))}
          </select>
        </SettingRow>
      </SectionPanel>

      {/* How & Where Data Is Stored */}
      <SectionPanel
        title="How &amp; Where Data Is Stored"
        description="All audio processing, model weights, preferences, and dictation history stay locally on your device. Nothing is uploaded to external servers."
        rightSlot={
          <button
            type="button"
            onClick={handleOpenFolder}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <FolderOpen size={13} />
            <span>Open Data Folder</span>
          </button>
        }
      >
        <SettingRow
          label="Application data directory"
          description="Root folder managed by the Rust desktop core (browser preview mirrors to localStorage)."
        >
          <code
            className="font-mono-code text-xs px-2.5 py-1 rounded-lg"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
            }}
          >
            {appPaths?.dataDir ?? '%APPDATA%\\com.voca.desktop\\'}
          </code>
        </SettingRow>

        <SettingRow
          label="Settings file"
          description="Stores shortcuts, selected model, per-model tuning, theme, and advanced preferences as JSON."
        >
          <code
            className="font-mono-code text-xs px-2.5 py-1 rounded-lg"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
            }}
          >
            {appPaths?.settingsPath ?? 'settings.json'}
          </code>
        </SettingRow>

        <SettingRow
          label="Dictations history"
          description="Local JSON log of captured transcripts, timestamps, durations, and model metadata."
        >
          <code
            className="font-mono-code text-xs px-2.5 py-1 rounded-lg"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
            }}
          >
            {appPaths?.dictationsPath ?? 'dictations.json'}
          </code>
        </SettingRow>

        <SettingRow
          label="Downloaded models folder"
          description="Stores quantized GGML, ONNX, and Audio-LLM model weights on disk."
        >
          <code
            className="font-mono-code text-xs px-2.5 py-1 rounded-lg"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
            }}
          >
            {appPaths?.modelsDir ?? 'models/'}
          </code>
        </SettingRow>

        <SettingRow
          label="Manage local history"
          description={`Currently storing ${dictations.length} dictation(s) on this device.`}
        >
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleExportDictations}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <Download size={13} />
              <span>Export JSON</span>
            </button>

            <button
              type="button"
              onClick={clearDictations}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-rose-soft)',
                color: 'var(--voca-rose-text)',
              }}
            >
              <Trash2 size={13} />
              <span>Clear History</span>
            </button>
          </div>
        </SettingRow>
      </SectionPanel>
    </div>
  );
};
