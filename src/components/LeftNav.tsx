import React from 'react';
import { BarChart3, BookOpen, Boxes, Cpu, Home, Info, Mic, Sliders, Square } from 'lucide-react';
import { getModelById } from '../data/modelsCatalog';
import { useModelStore } from '../stores/modelStore';
import { usePipelineStore } from '../stores/pipelineStore';
import { useSettingsStore } from '../stores/settingsStore';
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
  const activeNav = useSettingsStore((s) => s.activeNav);
  const sidebarCollapsed = useSettingsStore((s) => s.sidebarCollapsed);
  const setActiveNav = useSettingsStore((s) => s.setActiveNav);
  const selectedModelId = useSettingsStore((s) => s.settings.selectedModelId);
  const transcribeShortcut = useSettingsStore((s) => s.settings.general.transcribeShortcut);
  const catalog = useModelStore((s) => s.catalog);
  const modelLoadedInMemory = useModelStore((s) => s.modelLoadedInMemory);
  const pipelineState = usePipelineStore((s) => s.pipelineState);
  const toggleDictation = usePipelineStore((s) => s.toggleDictation);

  const activeModel = getModelById(catalog, selectedModelId) ?? catalog[0];
  const isListening = pipelineState === 'listening';

  return (
    <aside
      aria-label="Primary navigation"
      className={`shrink-0 h-full flex flex-col justify-between select-none transition-[width] duration-200 overflow-hidden ${
        sidebarCollapsed ? 'w-[68px]' : 'w-[244px]'
      }`}
      style={{
        backgroundColor: 'var(--voca-surface)',
        borderRight: '1px solid var(--voca-border)',
      }}
    >
      <div className={`${sidebarCollapsed ? 'p-3' : 'p-5'} flex flex-col gap-6`}>
        {sidebarCollapsed ? (
          <div className="flex items-center justify-center py-0.5">
            <button
              type="button"
              onClick={() => setActiveNav('home')}
              title="Voca"
              aria-label="Voca Home"
              className="w-10 h-10 rounded-xl flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
            >
              <AcousticBlossomLogo size={30} animated={isListening} />
            </button>
          </div>
        ) : (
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
        )}

        <nav className="flex flex-col gap-1" aria-label="Sections">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const isActive = activeNav === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveNav(item.id)}
                title={sidebarCollapsed ? item.label : undefined}
                aria-label={item.label}
                className={`${
                  sidebarCollapsed
                    ? 'w-10 h-10 mx-auto justify-center px-0'
                    : 'w-full justify-between px-3 py-2.5 text-left'
                } flex items-center rounded-xl text-sm font-medium cursor-pointer transition-colors`}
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
                  {!sidebarCollapsed && <span>{item.label}</span>}
                </span>
                {!sidebarCollapsed && isActive && (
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

      <div
        className={`${sidebarCollapsed ? 'p-3' : 'p-4'} flex flex-col gap-3`}
        style={{ borderTop: '1px solid var(--voca-border)' }}
      >
        {sidebarCollapsed ? (
          <button
            type="button"
            onClick={() => setActiveNav('models')}
            title={`${activeModel?.name ?? selectedModelId} (${modelLoadedInMemory ? 'Ready in memory' : 'Unloaded'})`}
            aria-label={`Active model: ${activeModel?.name ?? selectedModelId}`}
            className="relative w-10 h-10 mx-auto rounded-xl flex items-center justify-center cursor-pointer transition-colors"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
              border: '1px solid var(--voca-border)',
            }}
          >
            <Boxes size={16} />
            <span
              className="absolute top-1.5 right-1.5 w-2 h-2 rounded-full"
              style={{
                backgroundColor: modelLoadedInMemory
                  ? 'var(--voca-state-ready)'
                  : 'var(--voca-text-subtle)',
              }}
            />
          </button>
        ) : (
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
                {activeModel?.name ?? selectedModelId}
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
              <span className="font-mono-code">{activeModel?.sizeLabel ?? ''}</span>
            </div>
          </button>
        )}

        {sidebarCollapsed ? (
          <button
            type="button"
            onClick={toggleDictation}
            title={isListening ? 'Stop dictation' : `Dictate (${transcribeShortcut})`}
            aria-label={isListening ? 'Stop dictation' : 'Start dictation'}
            className="w-10 h-10 mx-auto rounded-xl flex items-center justify-center cursor-pointer transition-colors"
            style={{
              backgroundColor: isListening ? 'var(--voca-rose)' : 'var(--voca-teal)',
              color: '#0B0C0F',
            }}
          >
            {isListening ? <Square size={15} /> : <Mic size={16} />}
          </button>
        ) : (
          <button
            type="button"
            onClick={toggleDictation}
            title={transcribeShortcut}
            className="w-full flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-xl text-sm font-semibold cursor-pointer transition-colors"
            style={{
              backgroundColor: isListening ? 'var(--voca-rose)' : 'var(--voca-teal)',
              color: '#0B0C0F',
            }}
          >
            <span className="flex items-center gap-2 shrink-0">
              {isListening ? <Square size={15} /> : <Mic size={15} />}
              <span>{isListening ? 'Stop' : 'Dictate'}</span>
            </span>
            <span className="font-mono-code text-[11px] font-medium opacity-70 truncate max-w-[115px]">
              {transcribeShortcut.replace(/\+/g, ' + ')}
            </span>
          </button>
        )}
      </div>
    </aside>
  );
};
