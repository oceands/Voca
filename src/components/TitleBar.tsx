import React, { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Copy, Minus, Moon, PanelLeft, Square, Sun, X } from 'lucide-react';
import { isTauriRuntime } from '../lib/bridge';
import { useSettingsStore } from '../stores/settingsStore';

export const TitleBar: React.FC = () => {
  const sidebarCollapsed = useSettingsStore((s) => s.sidebarCollapsed);
  const settingsHydrated = useSettingsStore((s) => s.settingsHydrated);
  const onboardingCompleted = useSettingsStore((s) => s.settings.onboardingCompleted);
  const toggleSidebar = useSettingsStore((s) => s.toggleSidebar);
  const theme = useSettingsStore((s) => s.settings.appearance.theme);
  const updateSettings = useSettingsStore((s) => s.updateSettings);

  const showSidebarToggle = !settingsHydrated || onboardingCompleted;

  const [isMaximized, setIsMaximized] = useState(false);
  const [closeHovered, setCloseHovered] = useState(false);

  const prefersLight =
    typeof window !== 'undefined' &&
    Boolean(window.matchMedia?.('(prefers-color-scheme: light)').matches);
  const isLight = theme === 'pearl' || (theme === 'system' && prefersLight);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    let mounted = true;
    win
      .isMaximized()
      .then((val) => {
        if (mounted) setIsMaximized(val);
      })
      .catch(() => undefined);

    const unlistenPromise = win.onResized(() => {
      win
        .isMaximized()
        .then((val) => {
          if (mounted) setIsMaximized(val);
        })
        .catch(() => undefined);
    });

    return () => {
      mounted = false;
      unlistenPromise.then((fn) => fn()).catch(() => undefined);
    };
  }, []);

  const handleToggleTheme = () => {
    const nextTheme = isLight ? 'obsidian' : 'pearl';
    updateSettings((prev) => ({
      ...prev,
      appearance: { ...prev.appearance, theme: nextTheme },
    }));
  };

  const handleMinimize = () => {
    if (!isTauriRuntime()) return;
    getCurrentWindow().minimize().catch(() => undefined);
  };

  const handleToggleMaximize = () => {
    if (!isTauriRuntime()) return;
    getCurrentWindow().toggleMaximize().catch(() => undefined);
  };

  const handleClose = () => {
    if (!isTauriRuntime()) return;
    getCurrentWindow().close().catch(() => undefined);
  };

  return (
    <header
      className="h-[38px] w-full shrink-0 flex items-center justify-between px-2.5 select-none"
      style={{
        backgroundColor: 'var(--voca-surface)',
        borderBottom: '1px solid var(--voca-border)',
      }}
    >
      <div className="flex items-center gap-1">
        {showSidebarToggle && (
          <button
            type="button"
            onClick={toggleSidebar}
            aria-label={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            title={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            className="w-7 h-7 rounded-lg flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <PanelLeft size={15} />
          </button>
        )}
      </div>

      <div
        data-tauri-drag-region
        onDoubleClick={handleToggleMaximize}
        className="flex-1 h-full"
      />

      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={handleToggleTheme}
          aria-label={isLight ? 'Switch to dark theme' : 'Switch to light theme'}
          title={isLight ? 'Switch to Obsidian (Dark)' : 'Switch to Pearl (Light)'}
          className="w-7 h-7 rounded-lg flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          {isLight ? <Moon size={15} /> : <Sun size={15} />}
        </button>

        <span
          className="w-px h-4 mx-1"
          style={{ backgroundColor: 'var(--voca-border)' }}
          aria-hidden="true"
        />

        <button
          type="button"
          onClick={handleMinimize}
          aria-label="Minimize window"
          title="Minimize"
          className="w-7 h-7 rounded-lg flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          <Minus size={14} />
        </button>

        <button
          type="button"
          onClick={handleToggleMaximize}
          aria-label={isMaximized ? 'Restore window' : 'Maximize window'}
          title={isMaximized ? 'Restore' : 'Maximize'}
          className="w-7 h-7 rounded-lg flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          {isMaximized ? <Copy size={12} /> : <Square size={12} />}
        </button>

        <button
          type="button"
          onClick={handleClose}
          onMouseEnter={() => setCloseHovered(true)}
          onMouseLeave={() => setCloseHovered(false)}
          aria-label="Close window"
          title="Close"
          className="w-7 h-7 rounded-lg flex items-center justify-center cursor-pointer transition-colors"
          style={{
            backgroundColor: closeHovered ? '#E5484D' : 'transparent',
            color: closeHovered ? '#FFFFFF' : 'var(--voca-text-muted)',
          }}
        >
          <X size={15} />
        </button>
      </div>
    </header>
  );
};
