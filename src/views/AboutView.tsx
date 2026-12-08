import React, { useState } from 'react';
import { Download, FolderOpen, Loader2, RefreshCw, ShieldCheck, Trash2 } from 'lucide-react';
import { AcousticBlossomLogo } from '../components/AcousticBlossomLogo';
import { SectionPanel, SettingRow } from '../components/SettingsPrimitives';
import { bridge, isTauriRuntime } from '../lib/bridge';
import { SORTED_LANGUAGES } from '../data/languages';
import { useVoca } from '../store/VocaContext';
import type { ThemeMode, UpdateCheckResult } from '../types/voca';

const THEME_OPTIONS: { value: ThemeMode; label: string }[] = [
  { value: 'obsidian', label: 'Obsidian (Dark)' },
  { value: 'pearl', label: 'Pearl (Light)' },
  { value: 'system', label: 'System Default' },
];

export const AboutView: React.FC = () => {
  const { settings, updateSettings, appPaths, dictations, clearDictations, showToast } =
    useVoca();
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);

  const handleCheckForUpdates = async () => {
    setCheckingUpdate(true);
    try {
      const res = await bridge.checkForUpdates();
      setUpdateResult(res);
    } catch (err) {
      setUpdateResult({
        status: 'error',
        currentVersion: appPaths?.version ?? '0.1.0',
        message: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setCheckingUpdate(false);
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

  const runtimeLabel = isTauriRuntime() ? 'Tauri v2 Native (Rust)' : 'Vite Web Preview';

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
                v{appPaths?.version ?? '0.1.0'} (V1)
              </span>
            </div>
            <p className="text-xs mt-1.5" style={{ color: 'var(--voca-text-muted)' }}>
              Open-source local voice dictation · {runtimeLabel}
            </p>
          </div>
        </div>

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

      {/* Software Updates */}
      <SectionPanel
        title="Software Updates"
        description="Check GitHub Releases for signed Windows and macOS updates."
        rightSlot={
          <button
            type="button"
            onClick={handleCheckForUpdates}
            disabled={checkingUpdate}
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
        }
      >
        <SettingRow
          label="Installed version"
          description={
            updateResult
              ? updateResult.message
              : 'Updates are checked only when you click Check for Updates.'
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
                    ? 'Dev / Unsigned build'
                    : 'Check failed'
              : `v${appPaths?.version ?? '0.1.0'}`}
          </span>
        </SettingRow>
      </SectionPanel>

      {/* Appearance & Application Language */}
      <SectionPanel
        title="Theme &amp; Language"
        description="Switch between Obsidian (Dark) and Pearl (Light), or choose the interface language."
      >
        <SettingRow
          label="Application theme"
          description="Obsidian uses deep obsidian charcoal (#0B0C0F); Pearl uses crisp light paper (#F8F9FA)."
        >
          <div
            className="inline-flex rounded-xl p-1 gap-1"
            style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
          >
            {THEME_OPTIONS.map((opt) => {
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
                  className="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer transition-colors"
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
        </SettingRow>

        <SettingRow
          label="Application language"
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
