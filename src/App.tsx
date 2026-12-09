import React from 'react';
import { DictationPill } from './components/DictationPill';
import { LeftNav } from './components/LeftNav';
import { NoticeBanner } from './components/NoticeBanner';
import { PermissionBanner } from './components/PermissionBanner';
import { TitleBar } from './components/TitleBar';
import { isTauriRuntime } from './lib/bridge';
import { usePipelineStore } from './stores/pipelineStore';
import { useSettingsStore } from './stores/settingsStore';
import { useAppBootstrap } from './stores/useAppBootstrap';
import { AboutView } from './views/AboutView';
import { AdvancedView } from './views/AdvancedView';
import { DictionaryView } from './views/DictionaryView';
import { GeneralView } from './views/GeneralView';
import { HomeView } from './views/HomeView';
import { InsightsView } from './views/InsightsView';
import { ModelsView } from './views/ModelsView';
import { OnboardingView } from './views/onboarding/OnboardingView';

const WebPreviewPill: React.FC = () => {
  const pipelineState = usePipelineStore((s) => s.pipelineState);
  const liveTranscript = usePipelineStore((s) => s.liveTranscript);
  const audioLevels = usePipelineStore((s) => s.audioLevels);
  const testPillActive = usePipelineStore((s) => s.testPillActive);
  const startDictation = usePipelineStore((s) => s.startDictation);
  const cancelDictation = usePipelineStore((s) => s.cancelDictation);
  const overlayPosition = useSettingsStore((s) => s.settings.advanced.overlayPosition);
  const transcribeShortcut = useSettingsStore((s) => s.settings.general.transcribeShortcut);

  const effectivePipelineState =
    testPillActive && pipelineState === 'idle' ? 'listening' : pipelineState;
  const isPillVisible = overlayPosition !== 'hidden';

  return (
    <DictationPill
      visible={isPillVisible}
      pipelineState={effectivePipelineState}
      audioLevels={audioLevels}
      streamText={liveTranscript ? { committed: liveTranscript, tentative: '' } : undefined}
      position={overlayPosition}
      shortcut={transcribeShortcut}
      onStartDictation={startDictation}
      onDismiss={cancelDictation}
    />
  );
};

export const App: React.FC = () => {
  useAppBootstrap();

  const activeNav = useSettingsStore((s) => s.activeNav);
  const settingsHydrated = useSettingsStore((s) => s.settingsHydrated);
  const onboardingCompleted = useSettingsStore((s) => s.settings.onboardingCompleted);
  const onboardingStep = useSettingsStore((s) => s.settings.onboardingStep);
  const toastMessage = useSettingsStore((s) => s.toastMessage);

  const showOnboarding = settingsHydrated && !onboardingCompleted;
  const allowPreviewPill = !showOnboarding || onboardingStep >= 4;

  const renderActiveView = () => {
    switch (activeNav) {
      case 'home':
        return <HomeView />;
      case 'insights':
        return <InsightsView />;
      case 'dictionary':
        return <DictionaryView />;
      case 'models':
        return <ModelsView />;
      case 'general':
        return <GeneralView />;
      case 'advanced':
        return <AdvancedView />;
      case 'about':
        return <AboutView />;
    }
  };

  return (
    <div
      className="h-screen w-screen flex flex-col overflow-hidden"
      style={{ backgroundColor: 'var(--voca-bg)', color: 'var(--voca-text)' }}
    >
      <TitleBar />

      {showOnboarding ? (
        <OnboardingView />
      ) : (
        <div className="flex-1 flex min-h-0 overflow-hidden">
          <LeftNav />

          <main className="flex-1 h-full overflow-y-auto px-8 py-7">
            <div className="max-w-4xl mx-auto pb-16">
              <PermissionBanner />
              <NoticeBanner />
              {renderActiveView()}
            </div>
          </main>
        </div>
      )}

      {!isTauriRuntime() && allowPreviewPill && <WebPreviewPill />}

      {toastMessage && (
        <div
          role="status"
          aria-live="polite"
          className="fixed bottom-6 right-6 z-50 px-4 py-2 rounded-full font-mono-code text-xs font-medium"
          style={{
            backgroundColor: 'var(--voca-text)',
            color: 'var(--voca-bg)',
            boxShadow: 'var(--voca-shadow-md)',
          }}
        >
          {toastMessage}
        </div>
      )}
    </div>
  );
};

export default App;
