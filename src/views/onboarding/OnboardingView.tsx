import React, { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowLeft, ArrowRight, Loader2 } from 'lucide-react';
import { getModelById } from '../../data/modelsCatalog';
import { bridge, isTauriRuntime } from '../../lib/bridge';
import { useModelStore } from '../../stores/modelStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { DictationEntry } from '../../types/voca';
import { MicrophoneCheckStep } from './MicrophoneCheckStep';
import { ReadyStep } from './ReadyStep';
import { ShortcutCheckStep } from './ShortcutCheckStep';
import { pickCuratedStarterModels, StarterModelStep } from './StarterModelStep';
import { TryItStep } from './TryItStep';
import { WelcomeLanguagesStep } from './WelcomeLanguagesStep';

const TOTAL_STEPS = 6;

export const OnboardingView: React.FC = () => {
  const settings = useSettingsStore((s) => s.settings);
  const setOnboardingStep = useSettingsStore((s) => s.setOnboardingStep);
  const completeOnboarding = useSettingsStore((s) => s.completeOnboarding);

  const catalog = useModelStore((s) => s.catalog);
  const computeTier = useModelStore((s) => s.computeTier);
  const installedModelIds = useModelStore((s) => s.installedModelIds);
  const downloadingModels = useModelStore((s) => s.downloadingModels);
  const downloadModel = useModelStore((s) => s.downloadModel);

  const [step, setStep] = useState<number>(() =>
    Math.max(0, Math.min(TOTAL_STEPS - 1, settings.onboardingStep || 0))
  );
  const [starterModelId, setStarterModelId] = useState<string>(() => {
    if (installedModelIds.length > 0) {
      return installedModelIds.includes(settings.selectedModelId)
        ? settings.selectedModelId
        : installedModelIds[0];
    }
    const curated = pickCuratedStarterModels(catalog, settings.selectedLanguages, computeTier);
    return curated[0]?.model.id ?? settings.selectedModelId;
  });
  const [micConfirmed, setMicConfirmed] = useState(false);
  const [shortcutVerified, setShortcutVerified] = useState(false);
  const [practiceEntry, setPracticeEntry] = useState<DictationEntry | null>(null);
  const userPickedModelRef = useRef(false);

  const handleSelectStarter = (modelId: string) => {
    userPickedModelRef.current = true;
    setStarterModelId(modelId);
  };

  // Keep default starter synced with existing installed models or recommended model until user picks one
  useEffect(() => {
    if (userPickedModelRef.current) return;
    if (installedModelIds.length > 0 && step === 0) {
      setStarterModelId(
        installedModelIds.includes(settings.selectedModelId)
          ? settings.selectedModelId
          : installedModelIds[0]
      );
      return;
    }
    if (installedModelIds.length === 0 && step === 0) {
      const curated = pickCuratedStarterModels(catalog, settings.selectedLanguages, computeTier);
      if (curated[0]) {
        setStarterModelId(curated[0].model.id);
      }
    }
  }, [catalog, computeTier, installedModelIds, settings.selectedLanguages, settings.selectedModelId, step]);

  // Gate global dictation shortcut: suppressed during steps 0-3, active from step 4 (Try It) onward
  useEffect(() => {
    if (!isTauriRuntime()) return;
    bridge.setShortcutDictationEnabled(step >= 4).catch(() => undefined);
    if (step >= 4 && settings.advanced.overlayPosition !== 'hidden') {
      bridge.setPillState(false, settings.advanced.overlayPosition).catch(() => undefined);
    }
  }, [settings.advanced.overlayPosition, step]);

  // Restore full dictation shortcuts and pill dock when leaving onboarding
  useEffect(() => {
    return () => {
      if (isTauriRuntime()) {
        bridge.stopMicMonitor().catch(() => undefined);
        bridge.setShortcutKeyMonitor(false).catch(() => undefined);
        bridge.setShortcutDictationEnabled(true).catch(() => undefined);
      }
    };
  }, []);

  const goToStep = (next: number) => {
    const clamped = Math.max(0, Math.min(TOTAL_STEPS - 1, next));
    setStep(clamped);
    setOnboardingStep(clamped);
  };

  const handleFinish = () => {
    if (isTauriRuntime()) {
      bridge.setShortcutDictationEnabled(true).catch(() => undefined);
      if (settings.advanced.overlayPosition !== 'hidden') {
        bridge.setPillState(false, settings.advanced.overlayPosition).catch(() => undefined);
      }
    }
    completeOnboarding();
  };

  const handleContinue = () => {
    if (step === 1) {
      if (
        !installedModelIds.includes(starterModelId) &&
        downloadingModels[starterModelId] === undefined
      ) {
        downloadModel(starterModelId);
      }
    }
    if (step >= TOTAL_STEPS - 1) {
      handleFinish();
      return;
    }
    goToStep(step + 1);
  };

  const activeDownloadEntry = useMemo(() => {
    const entries = Object.entries(downloadingModels);
    if (entries.length === 0) return null;
    const [modelId, progress] = entries[0];
    const spec = getModelById(catalog, modelId);
    return { name: spec?.name ?? modelId, progress };
  }, [catalog, downloadingModels]);

  return (
    <div className="relative flex-1 h-full overflow-y-auto flex flex-col justify-between">
      {/* Subtle ambient cymatic orb glow behind onboarding */}
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-0 overflow-hidden"
        style={{ zIndex: 0 }}
      >
        <div
          className="absolute left-1/2 top-1/3 -translate-x-1/2 -translate-y-1/2 w-[680px] h-[420px] rounded-full blur-3xl"
          style={{
            background:
              'radial-gradient(ellipse at 35% 40%, rgba(0, 212, 180, 0.08), transparent 62%), radial-gradient(ellipse at 70% 60%, rgba(255, 77, 121, 0.06), transparent 60%)',
          }}
        />
      </div>

      {/* Top progress bar & background download chip */}
      <div className="relative z-10 w-full max-w-2xl mx-auto px-8 pt-6 flex items-center justify-between gap-4">
        <div className="w-28">
          {activeDownloadEntry && step >= 2 && step <= 4 && (
            <span
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium whitespace-nowrap"
              style={{
                backgroundColor: 'var(--voca-surface)',
                color: 'var(--voca-teal-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <Loader2 size={11} className="animate-spin shrink-0" />
              <span className="truncate max-w-[120px]">{activeDownloadEntry.name}</span>
              <span className="font-mono-code">{activeDownloadEntry.progress}%</span>
            </span>
          )}
        </div>

        <div className="flex items-center gap-1.5" aria-label={`Step ${step + 1} of ${TOTAL_STEPS}`}>
          {Array.from({ length: TOTAL_STEPS }, (_, idx) => {
            const isCurrent = idx === step;
            const isDone = idx < step;
            return (
              <button
                key={idx}
                type="button"
                disabled={idx > step}
                onClick={() => idx <= step && goToStep(idx)}
                aria-label={`Step ${idx + 1}`}
                className={`h-1.5 rounded-full transition-all duration-200 ${
                  isCurrent ? 'w-7' : 'w-4'
                } ${idx <= step ? 'cursor-pointer' : 'cursor-default'}`}
                style={{
                  backgroundColor: isCurrent
                    ? 'var(--voca-teal)'
                    : isDone
                      ? 'var(--voca-text-muted)'
                      : 'var(--voca-border-strong)',
                }}
              />
            );
          })}
        </div>

        <div className="w-28 flex justify-end">
          <button
            type="button"
            onClick={handleFinish}
            className="text-xs font-medium cursor-pointer hover:underline"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            Skip setup
          </button>
        </div>
      </div>

      {/* Main Centered Step Stage */}
      <div className="relative z-10 w-full max-w-2xl mx-auto px-8 py-6 flex-1 flex flex-col justify-center">
        <div key={step} className="animate-voca-step">
          {step === 0 && <WelcomeLanguagesStep />}
          {step === 1 && (
            <StarterModelStep
              selectedStarterId={starterModelId}
              onSelectStarter={handleSelectStarter}
            />
          )}
          {step === 2 && (
            <MicrophoneCheckStep
              confirmed={micConfirmed}
              onConfirm={() => {
                setMicConfirmed(true);
                goToStep(3);
              }}
            />
          )}
          {step === 3 && (
            <ShortcutCheckStep
              verified={shortcutVerified}
              onVerified={() => setShortcutVerified(true)}
            />
          )}
          {step === 4 && (
            <TryItStep
              starterModelId={starterModelId}
              practiceEntry={practiceEntry}
              onPracticeCaptured={setPracticeEntry}
            />
          )}
          {step === 5 && (
            <ReadyStep
              starterModelId={starterModelId}
              practiceEntry={practiceEntry}
              onJumpToStep={goToStep}
            />
          )}
        </div>
      </div>

      {/* Footer Back / Continue Navigation */}
      <div className="relative z-10 w-full max-w-2xl mx-auto px-8 pb-7 flex items-center justify-between">
        <div>
          {step > 0 && (
            <button
              type="button"
              onClick={() => goToStep(step - 1)}
              className="inline-flex items-center gap-1.5 text-sm font-medium cursor-pointer px-2 py-1.5 rounded-lg transition-colors hover:bg-[var(--voca-surface-subtle)]"
              style={{ color: 'var(--voca-text-muted)' }}
            >
              <ArrowLeft size={15} />
              <span>Back</span>
            </button>
          )}
        </div>

        <button
          type="button"
          onClick={handleContinue}
          className="inline-flex items-center gap-2 px-5 py-2.5 rounded-xl text-sm font-semibold cursor-pointer transition-colors"
          style={{
            backgroundColor: 'var(--voca-teal)',
            color: '#0B0C0F',
          }}
        >
          <span>{step === TOTAL_STEPS - 1 ? 'Open Voca' : 'Continue'}</span>
          <ArrowRight size={15} />
        </button>
      </div>
    </div>
  );
};
