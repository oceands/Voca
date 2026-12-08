import React from 'react';
import { DictationPill } from './components/DictationPill';
import { LeftNav } from './components/LeftNav';
import { NoticeBanner } from './components/NoticeBanner';
import { PermissionBanner } from './components/PermissionBanner';
import { isTauriRuntime } from './lib/bridge';
import { VocaProvider, useVoca } from './store/VocaContext';
import { AboutView } from './views/AboutView';
import { AdvancedView } from './views/AdvancedView';
import { DictionaryView } from './views/DictionaryView';
import { GeneralView } from './views/GeneralView';
import { HomeView } from './views/HomeView';
import { InsightsView } from './views/InsightsView';
import { ModelsView } from './views/ModelsView';

const VocaShell: React.FC = () => {
  const {
    activeNav,
    pipelineState,
    liveTranscript,
    audioLevels,
    isPillVisible,
    settings,
    cancelDictation,
    toastMessage,
  } = useVoca();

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
      className="h-screen w-screen flex overflow-hidden"
      style={{ backgroundColor: 'var(--voca-bg)', color: 'var(--voca-text)' }}
    >
      {/* Left Navigation Bar */}
      <LeftNav />

      {/* Main Scrollable Content Area */}
      <main className="flex-1 h-full overflow-y-auto px-8 py-7">
        <div className="max-w-4xl mx-auto pb-16">
          <PermissionBanner />
          <NoticeBanner />
          {renderActiveView()}
        </div>
      </main>

      {/* Minimal Floating Dictation Pill (web preview; native Tauri uses dedicated pill window) */}
      {!isTauriRuntime() && (
        <DictationPill
          visible={isPillVisible}
          pipelineState={pipelineState}
          audioLevels={audioLevels}
          streamText={liveTranscript ? { committed: liveTranscript, tentative: '' } : undefined}
          position={settings.advanced.overlayPosition}
          onDismiss={cancelDictation}
        />
      )}

      {/* Toast Notification */}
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

export const App: React.FC = () => {
  return (
    <VocaProvider>
      <VocaShell />
    </VocaProvider>
  );
};

export default App;
