import React from 'react';
import { BarChart3, BookOpen, Boxes, Cpu, Home, Info, Mic, Sliders, Square } from 'lucide-react';
import { useVoca } from '../store/VocaContext';
import type { NavSection } from '../types/voca';
import { AcousticBlossomLogo } from './AcousticBlossomLogo';

const NAV_ITEMS: { id: NavSection; label: string; icon: React.ComponentType<{ size?: number }> }[] = [
  { id: 'home', label: 'Home', icon: Home },
  { id: 'insights', label: 'Insights', icon: BarChart3 },
  { id: 'dictionary', label: 'Dictionary', icon: BookOpen },
  { id: 'models', label: 'Models', icon: Boxes },
  { id: 'general', label: 'General', icon: Sliders },
  { id: 'advanced', label: 'Advanced', icon: Cpu },
  { id: 'about', label: 'About', icon: Info },
];

export const LeftNav: React.FC = () => {
  const {
    activeNav,
    setActiveNav,
    activeModel,
    modelLoadedInMemory,
    pipelineState,
    toggleDictation,
    settings,
  } = useVoca();

  const isListening = pipelineState === 'listening';

  return (
    <aside
      aria-label="Primary navigation"
      className="w-[244px] shrink-0 h-full flex flex-col justify-between select-none"
      style={{
        backgroundColor: 'var(--voca-surface)',
        borderRight: '1px solid var(--voca-border)',
      }}
    >
      {/* Top Brand Header + Navigation */}
      <div className="p-5 flex flex-col gap-6">
        <div className="flex items-center justify-between px-1">
          <div className="flex items-center gap-2.5">
            <AcousticBlossomLogo size={30} animated={isListening} />
            <span
              className="font-display text-[26px] leading-none tracking-[-0.02em]"
              style={{ color: 'var(--voca-text)' }}
            >
              Voca
            </span>
          </div>
          <span
            className="font-mono-code text-xs px-2 py-0.5 rounded-full"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
              border: '1px solid var(--voca-border)',
            }}
          >
            v0.1.0
          </span>
        </div>

        <nav className="flex flex-col gap-1" aria-label="Sections">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeNav === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveNav(item.id)}
                className="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-sm font-medium cursor-pointer transition-colors text-left"
                style={{
                  backgroundColor: isActive ? 'var(--voca-surface-subtle)' : 'transparent',
                  color: isActive ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                  border: isActive
                    ? '1px solid var(--voca-border-strong)'
                    : '1px solid transparent',
                }}
              >
                <span className="flex items-center gap-3">
                  <span
                    style={{
                      color: isActive ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
                    }}
                  >
                    <Icon size={17} />
                  </span>
                  <span>{item.label}</span>
                </span>
                {isActive && (
                  <span
                    className="w-1.5 h-1.5 rounded-full"
                    style={{ backgroundColor: 'var(--voca-teal)' }}
                  />
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Bottom Active Model + Quick Dictate Trigger */}
      <div
        className="p-4 flex flex-col gap-3"
        style={{ borderTop: '1px solid var(--voca-border)' }}
      >
        <button
          type="button"
          onClick={() => setActiveNav('models')}
          className="w-full text-left px-3 py-2.5 rounded-xl cursor-pointer transition-colors"
          style={{
            backgroundColor: 'var(--voca-surface-subtle)',
            border: '1px solid var(--voca-border)',
          }}
        >
          <div className="flex items-center justify-between gap-2">
            <span
              className="text-xs font-medium truncate"
              style={{ color: 'var(--voca-text)' }}
            >
              {activeModel.name}
            </span>
            <span
              className="w-2 h-2 rounded-full shrink-0"
              title={modelLoadedInMemory ? 'Loaded in memory' : 'Unloaded'}
              style={{
                backgroundColor: modelLoadedInMemory
                  ? 'var(--voca-state-ready)'
                  : 'var(--voca-text-subtle)',
              }}
            />
          </div>
          <div
            className="text-xs mt-0.5 flex items-center justify-between"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <span>{modelLoadedInMemory ? 'Ready in memory' : 'Unloaded'}</span>
            <span className="font-mono-code">{activeModel.sizeLabel}</span>
          </div>
        </button>

        <button
          type="button"
          onClick={toggleDictation}
          className="w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-semibold cursor-pointer transition-colors"
          style={{
            backgroundColor: isListening ? 'var(--voca-rose)' : 'var(--voca-teal)',
            color: '#0B0C0F',
          }}
        >
          <span className="flex items-center gap-2">
            {isListening ? <Square size={15} /> : <Mic size={15} />}
            <span>{isListening ? 'Stop' : 'Dictate'}</span>
          </span>
          <span
            className="font-mono-code text-xs px-1.5 py-0.5 rounded"
            style={{
              backgroundColor: 'rgba(11, 12, 15, 0.16)',
              color: '#0B0C0F',
            }}
          >
            {settings.general.transcribeShortcut.replace('Ctrl+', '^')}
          </span>
        </button>
      </div>
    </aside>
  );
};
