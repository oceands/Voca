import React, { useCallback, useEffect, useRef, useState } from 'react';
import ReactDOM from 'react-dom/client';
import { DictationPill } from '../components/DictationPill';
import { bridge } from '../lib/bridge';
import '../styles/app.css';
import type { OverlayPosition, PipelineState, StreamTextPayload, ThemeMode } from '../types/voca';

const StandalonePill: React.FC = () => {
  const [state, setState] = useState<PipelineState>('idle');
  const [levels, setLevels] = useState<number[]>(Array(9).fill(0.24));
  const [streamText, setStreamText] = useState<StreamTextPayload>({
    committed: '',
    tentative: '',
  });
  const [theme, setTheme] = useState<ThemeMode>('obsidian');
  const [shortcut, setShortcut] = useState<string>('Ctrl+Shift+Space');
  const [overlayPosition, setOverlayPosition] = useState<OverlayPosition>('bottom-center');
  const lastSizeRef = useRef<{ w: number; h: number }>({ w: 0, h: 0 });

  useEffect(() => {
    const applyTheme = () => {
      const prefersLight =
        window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches;
      const resolvedLight = theme === 'pearl' || (theme === 'system' && prefersLight);
      if (resolvedLight) {
        document.documentElement.setAttribute('data-theme', 'light');
      } else {
        document.documentElement.removeAttribute('data-theme');
      }
    };
    applyTheme();
    const mq = window.matchMedia('(prefers-color-scheme: light)');
    mq.addEventListener?.('change', applyTheme);
    return () => mq.removeEventListener?.('change', applyTheme);
  }, [theme]);

  useEffect(() => {
    let active = true;
    const unlisteners: Array<() => void> = [];

    (async () => {
      const saved = await bridge.loadSettings().catch(() => null);
      if (active && saved) {
        if (saved.appearance?.theme) {
          setTheme(saved.appearance.theme);
        }
        if (saved.general?.transcribeShortcut) {
          setShortcut(saved.general.transcribeShortcut);
        }
        if (saved.advanced?.overlayPosition) {
          setOverlayPosition(saved.advanced.overlayPosition);
        }
      }

      const u1 = await bridge.onPipelineState((next) => {
        if (!active) return;
        setState(next);
        if (next === 'idle') {
          setStreamText({ committed: '', tentative: '' });
          lastSizeRef.current = { w: 0, h: 0 };
        }
      });
      const u2 = await bridge.onAudioLevels((lv) => {
        if (active && Array.isArray(lv)) setLevels(lv);
      });
      const u3 = await bridge.onStreamText((payload) => {
        if (active && payload) setStreamText(payload);
      });
      const u4 = await bridge.onThemeChanged((nextTheme) => {
        if (active && nextTheme) setTheme(nextTheme);
      });
      const u5 = await bridge.onSettingsChanged((nextSettings) => {
        if (!active || !nextSettings) return;
        if (nextSettings.appearance?.theme) {
          setTheme(nextSettings.appearance.theme);
        }
        if (nextSettings.general?.transcribeShortcut) {
          setShortcut(nextSettings.general.transcribeShortcut);
        }
        if (nextSettings.advanced?.overlayPosition) {
          setOverlayPosition(nextSettings.advanced.overlayPosition);
        }
      });
      unlisteners.push(u1, u2, u3, u4, u5);
    })();

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  const handleContentSizeChange = useCallback((w: number, h: number) => {
    const prev = lastSizeRef.current;
    if (Math.abs(w - prev.w) < 3 && Math.abs(h - prev.h) < 3) return;
    lastSizeRef.current = { w, h };
    bridge.resizePillWindow(w, h).catch(() => undefined);
  }, []);

  return (
    <DictationPill
      visible
      standalone
      pipelineState={state}
      audioLevels={levels}
      streamText={streamText}
      position={overlayPosition}
      shortcut={shortcut}
      onStartDictation={() => {
        bridge.startRecording().catch(() => undefined);
      }}
      onContentSizeChange={handleContentSizeChange}
      onDismiss={() => {
        bridge.cancelRecording().catch(() => undefined);
      }}
    />
  );
};

ReactDOM.createRoot(document.getElementById('pill-root')!).render(
  <React.StrictMode>
    <StandalonePill />
  </React.StrictMode>
);
