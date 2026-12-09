import React from 'react';
import { ChevronRight, Sparkles } from 'lucide-react';
import { AcousticBlossomLogo } from '../../components/AcousticBlossomLogo';
import { ToggleSwitch } from '../../components/SettingsPrimitives';
import { getLanguageMeta } from '../../data/languages';
import { getModelById } from '../../data/modelsCatalog';
import { computeEntryWpm } from '../../lib/insights';
import { useModelStore } from '../../stores/modelStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { DictationEntry } from '../../types/voca';

interface ReadyStepProps {
  starterModelId: string;
  practiceEntry: DictationEntry | null;
  onJumpToStep: (step: number) => void;
}

export const ReadyStep: React.FC<ReadyStepProps> = ({
  starterModelId,
  practiceEntry,
  onJumpToStep,
}) => {
  const settings = useSettingsStore((s) => s.settings);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const catalog = useModelStore((s) => s.catalog);
  const installedModelIds = useModelStore((s) => s.installedModelIds);

  const displayModelId = installedModelIds.includes(starterModelId)
    ? starterModelId
    : settings.selectedModelId || starterModelId;
  const activeModel = getModelById(catalog, displayModelId);

  const wpm = practiceEntry ? computeEntryWpm(practiceEntry) : 0;
  const speedMultiplier = wpm > 0 ? Math.max(1.2, +(wpm / 42).toFixed(1)) : null;

  const languageSummary = settings.selectedLanguages
    .slice(0, 3)
    .map((code) => getLanguageMeta(code).name)
    .join(', ');
  const extraLangs =
    settings.selectedLanguages.length > 3
      ? ` +${settings.selectedLanguages.length - 3}`
      : '';

  const showFloatingPill = settings.advanced.overlayPosition !== 'hidden';

  return (
    <div className="flex flex-col items-center text-center gap-6">
      <div className="flex flex-col items-center gap-3">
        <AcousticBlossomLogo size={52} animated />
        <h1
          className="font-display text-[44px] sm:text-[48px] leading-[1.04] tracking-[-0.025em]"
          style={{ color: 'var(--voca-text)' }}
        >
          You&apos;re{' '}
          <em className="italic" style={{ color: 'var(--voca-teal-text)' }}>
            all set
          </em>
          .
        </h1>
        <p className="text-[15px]" style={{ color: 'var(--voca-text-muted)' }}>
          Voca stays ready in your menu bar or tray whenever inspiration strikes.
        </p>
      </div>

      {/* WPM Payoff Banner (shown when user tested dictation in Step 5) */}
      {wpm > 0 && speedMultiplier !== null && (
        <div
          className="w-full max-w-lg px-5 py-4 rounded-2xl flex items-center justify-between gap-4 text-left"
          style={{
            backgroundColor: 'var(--voca-teal-soft)',
            border: '1px solid var(--voca-teal)',
          }}
        >
          <div className="flex items-center gap-3">
            <Sparkles size={18} style={{ color: 'var(--voca-teal-text)' }} />
            <div>
              <div className="text-sm font-semibold" style={{ color: 'var(--voca-text)' }}>
                You spoke at{' '}
                <span className="font-mono-code" style={{ color: 'var(--voca-teal-text)' }}>
                  {wpm} WPM
                </span>
              </div>
              <div className="text-xs mt-0.5" style={{ color: 'var(--voca-text-muted)' }}>
                Compared against an average typing speed of 42 WPM
              </div>
            </div>
          </div>
          <span
            className="font-display text-3xl leading-none shrink-0"
            style={{ color: 'var(--voca-teal-text)' }}
          >
            {speedMultiplier}× faster
          </span>
        </div>
      )}

      {/* Summary & Quick Toggles Card */}
      <div
        className="w-full max-w-lg rounded-2xl overflow-hidden text-left divide-y"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
          boxShadow: 'var(--voca-shadow-md)',
        }}
      >
        <button
          type="button"
          onClick={() => onJumpToStep(0)}
          className="w-full px-5 py-3.5 flex items-center justify-between gap-4 cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
          style={{ borderColor: 'var(--voca-border)' }}
        >
          <span className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
            Languages
          </span>
          <span
            className="inline-flex items-center gap-1.5 text-xs font-medium"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <span>
              {languageSummary}
              {extraLangs}
            </span>
            <ChevronRight size={14} />
          </span>
        </button>

        <button
          type="button"
          onClick={() => onJumpToStep(1)}
          className="w-full px-5 py-3.5 flex items-center justify-between gap-4 cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
          style={{ borderColor: 'var(--voca-border)' }}
        >
          <span className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
            Speech model
          </span>
          <span
            className="inline-flex items-center gap-1.5 text-xs font-medium"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <span>{activeModel?.name ?? displayModelId}</span>
            <ChevronRight size={14} />
          </span>
        </button>

        <button
          type="button"
          onClick={() => onJumpToStep(3)}
          className="w-full px-5 py-3.5 flex items-center justify-between gap-4 cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
          style={{ borderColor: 'var(--voca-border)' }}
        >
          <span className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
            Shortcut
          </span>
          <span
            className="inline-flex items-center gap-1.5 font-mono-code text-xs"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <span>{settings.general.transcribeShortcut.replace(/\s*\+\s*/g, ' + ')}</span>
            <ChevronRight size={14} />
          </span>
        </button>

        <div
          className="px-5 py-3.5 flex items-center justify-between gap-4"
          style={{ borderColor: 'var(--voca-border)' }}
        >
          <div>
            <div className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
              Start Voca at login
            </div>
            <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              Launch silently in the background when you sign in.
            </div>
          </div>
          <ToggleSwitch
            label="Start Voca at login"
            checked={settings.advanced.launchOnStartup}
            onChange={(val) =>
              updateSettings((prev) => ({
                ...prev,
                advanced: { ...prev.advanced, launchOnStartup: val },
              }))
            }
          />
        </div>

        <div
          className="px-5 py-3.5 flex items-center justify-between gap-4"
          style={{ borderColor: 'var(--voca-border)' }}
        >
          <div>
            <div className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
              Show floating dictation pill
            </div>
            <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              Quick-access capsule at the edge of your screen.
            </div>
          </div>
          <ToggleSwitch
            label="Show floating dictation pill"
            checked={showFloatingPill}
            onChange={(val) =>
              updateSettings((prev) => ({
                ...prev,
                advanced: {
                  ...prev.advanced,
                  overlayPosition: val ? 'bottom-center' : 'hidden',
                },
              }))
            }
          />
        </div>
      </div>

      <p className="text-xs" style={{ color: 'var(--voca-text-subtle)' }}>
        You can change any of this later in Settings.
      </p>
    </div>
  );
};
