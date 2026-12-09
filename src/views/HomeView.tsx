import React, { useMemo, useState } from 'react';
import { ArrowRight, Check, Copy, Flame, Mic, Play, RotateCcw, Search, Square, Trash2, X } from 'lucide-react';
import { getModelById } from '../data/modelsCatalog';
import { computeEntryWpm, computeInsights } from '../lib/insights';
import { useHistoryStore } from '../stores/historyStore';
import { useModelStore } from '../stores/modelStore';
import { usePipelineStore } from '../stores/pipelineStore';
import { useSettingsStore } from '../stores/settingsStore';

function formatRelativeTime(iso: string): string {
  const diffSec = Math.max(0, Math.round((Date.now() - new Date(iso).getTime()) / 1000));
  if (diffSec < 60) return 'Just now';
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
  return new Date(iso).toLocaleDateString();
}

export const HomeView: React.FC = () => {
  const dictations = useHistoryStore((s) => s.dictations);
  const deleteDictation = useHistoryStore((s) => s.deleteDictation);
  const retryingId = useHistoryStore((s) => s.retryingId);
  const retryDictation = useHistoryStore((s) => s.retryDictation);
  const playDictationAudio = useHistoryStore((s) => s.playDictationAudio);

  const catalog = useModelStore((s) => s.catalog);

  const pipelineState = usePipelineStore((s) => s.pipelineState);
  const liveTranscript = usePipelineStore((s) => s.liveTranscript);
  const startDictation = usePipelineStore((s) => s.startDictation);
  const stopDictation = usePipelineStore((s) => s.stopDictation);
  const cancelDictation = usePipelineStore((s) => s.cancelDictation);

  const selectedModelId = useSettingsStore((s) => s.settings.selectedModelId);
  const transcribeShortcut = useSettingsStore((s) => s.settings.general.transcribeShortcut);
  const cancelShortcut = useSettingsStore((s) => s.settings.general.cancelShortcut);
  const setActiveNav = useSettingsStore((s) => s.setActiveNav);
  const showToast = useSettingsStore((s) => s.showToast);

  const activeModel = getModelById(catalog, selectedModelId) ?? catalog[0];
  const insights = useMemo(() => computeInsights(dictations), [dictations]);

  const [query, setQuery] = useState('');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return dictations;
    return dictations.filter(
      (d) =>
        d.text.toLowerCase().includes(q) ||
        d.modelName.toLowerCase().includes(q) ||
        (d.targetApp ?? '').toLowerCase().includes(q)
    );
  }, [dictations, query]);

  const handleCopy = (id: string, text: string) => {
    navigator.clipboard?.writeText(text).then(() => {
      setCopiedId(id);
      showToast('Copied dictation');
      window.setTimeout(() => setCopiedId((prev) => (prev === id ? null : prev)), 1500);
    });
  };

  const isListening = pipelineState === 'listening';
  const isTranscribing = pipelineState === 'transcribing';

  return (
    <div className="flex flex-col gap-6">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1
            className="font-display text-4xl leading-tight tracking-[-0.02em]"
            style={{ color: 'var(--voca-text)' }}
          >
            Home
          </h1>
          <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
            All dictations captured on this computer, ready to copy or reuse.
          </p>
        </div>

        <div className="flex items-center gap-2.5">
          <button
            type="button"
            onClick={() => setActiveNav('models')}
            className="px-3 py-2 rounded-xl text-xs font-medium cursor-pointer transition-colors"
            style={{
              backgroundColor: 'var(--voca-surface)',
              color: 'var(--voca-text-muted)',
              border: '1px solid var(--voca-border)',
            }}
          >
            Model: <span style={{ color: 'var(--voca-text)' }}>{activeModel.name}</span>
          </button>

          {isListening ? (
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={stopDictation}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-sm font-semibold cursor-pointer"
                style={{ backgroundColor: 'var(--voca-rose)', color: '#0B0C0F' }}
              >
                <Square size={14} />
                <span>Stop &amp; Transcribe</span>
              </button>
              <button
                type="button"
                onClick={cancelDictation}
                aria-label="Cancel dictation"
                className="p-2 rounded-xl cursor-pointer"
                style={{
                  backgroundColor: 'var(--voca-surface)',
                  color: 'var(--voca-text-muted)',
                  border: '1px solid var(--voca-border)',
                }}
              >
                <X size={16} />
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={startDictation}
              disabled={isTranscribing}
              className="inline-flex items-center gap-2.5 px-4 py-2 rounded-xl text-sm font-semibold cursor-pointer disabled:opacity-60 transition-colors"
              style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
            >
              <Mic size={15} />
              <span>{isTranscribing ? 'Transcribing…' : 'New Dictation'}</span>
              {!isTranscribing && (
                <>
                  <span className="w-px h-3.5 bg-current opacity-25" aria-hidden="true" />
                  <span className="font-mono-code text-[11px] font-medium opacity-75">
                    {transcribeShortcut.replace(/\s*\+\s*/g, ' + ')}
                  </span>
                </>
              )}
            </button>
          )}
        </div>
      </div>

      {/* Live Capture Strip (when active) */}
      {(isListening || isTranscribing) && (
        <div
          className="px-5 py-4 rounded-2xl flex items-center justify-between gap-4"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: isListening
              ? '1px solid var(--voca-rose)'
              : '1px solid var(--voca-teal)',
          }}
        >
          <div className="flex items-center gap-3 min-w-0">
            <span
              className="w-2.5 h-2.5 rounded-full shrink-0"
              style={{
                backgroundColor: isListening ? 'var(--voca-rose)' : 'var(--voca-teal)',
              }}
            />
            <div className="min-w-0">
              <div className="text-xs font-medium" style={{ color: 'var(--voca-text-muted)' }}>
                {isListening
                  ? `Listening via ${activeModel.name}…`
                  : `Transcribing with ${activeModel.name}…`}
              </div>
              <div className="text-sm mt-0.5 truncate" style={{ color: 'var(--voca-text)' }}>
                {liveTranscript || 'Speak naturally — press Stop or your shortcut when finished.'}
              </div>
            </div>
          </div>
          <span
            className="font-mono-code text-xs px-2.5 py-1 rounded-full shrink-0"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text-muted)',
            }}
          >
            {cancelShortcut} to cancel
          </span>
        </div>
      )}

      {/* Summary Metrics Strip + Link to Detailed Insights */}
      <div
        className="rounded-2xl overflow-hidden"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
        }}
      >
        <div className="grid grid-cols-2 md:grid-cols-4">
          <div className="px-5 py-3.5" style={{ borderRight: '1px solid var(--voca-border)' }}>
            <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              Total Words Dictated
            </div>
            <div
              className="text-xl font-semibold mt-0.5 font-mono-code"
              style={{ color: 'var(--voca-text)' }}
            >
              {insights.totalWords.toLocaleString()}
            </div>
          </div>

          <div className="px-5 py-3.5" style={{ borderRight: '1px solid var(--voca-border)' }}>
            <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              Words Per Minute
            </div>
            <div
              className="text-xl font-semibold mt-0.5 font-mono-code"
              style={{ color: 'var(--voca-teal-text)' }}
            >
              {insights.avgWpm} <span className="text-xs font-normal">WPM</span>
            </div>
          </div>

          <div className="px-5 py-3.5" style={{ borderRight: '1px solid var(--voca-border)' }}>
            <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              Current Streak
            </div>
            <div
              className="text-xl font-semibold mt-0.5 font-mono-code flex items-center gap-1.5"
              style={{ color: 'var(--voca-text)' }}
            >
              <Flame size={16} style={{ color: 'var(--voca-rose-text)' }} />
              <span>
                {insights.currentStreakDays}{' '}
                <span className="text-xs font-normal">
                  {insights.currentStreakDays === 1 ? 'day' : 'days'}
                </span>
              </span>
            </div>
          </div>

          <div className="px-5 py-3.5 flex items-center justify-between gap-2">
            <div>
              <div className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
                Dictations
              </div>
              <div
                className="text-xl font-semibold mt-0.5 font-mono-code"
                style={{ color: 'var(--voca-text)' }}
              >
                {insights.totalDictations}
              </div>
            </div>
            <button
              type="button"
              onClick={() => setActiveNav('insights')}
              className="inline-flex items-center gap-1 text-xs font-medium px-2.5 py-1.5 rounded-lg cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-teal-text)',
                border: '1px solid var(--voca-border)',
              }}
            >
              <span>Insights</span>
              <ArrowRight size={12} />
            </button>
          </div>
        </div>
      </div>

      {/* Search & Dictations Feed */}
      <div
        className="rounded-2xl overflow-hidden"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
        }}
      >
        <div
          className="px-4 py-3 flex items-center gap-2.5"
          style={{ borderBottom: '1px solid var(--voca-border)' }}
        >
          <Search size={15} style={{ color: 'var(--voca-text-subtle)' }} />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search dictations by text, model, or app..."
            className="w-full bg-transparent outline-none text-sm"
            style={{ color: 'var(--voca-text)' }}
          />
          {query && (
            <button
              type="button"
              onClick={() => setQuery('')}
              className="text-xs px-2 py-0.5 rounded cursor-pointer"
              style={{ color: 'var(--voca-text-muted)' }}
            >
              Clear
            </button>
          )}
        </div>

        {filtered.length === 0 ? (
          <div className="px-6 py-12 text-center">
            <div className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
              {dictations.length === 0 ? 'No dictations yet' : 'No matching dictations'}
            </div>
            <p className="text-xs mt-1" style={{ color: 'var(--voca-text-muted)' }}>
              {dictations.length === 0
                ? `Press ${transcribeShortcut} or click New Dictation to capture your first note.`
                : 'Try a different search keyword.'}
            </p>
          </div>
        ) : (
          <div className="divide-y" style={{ borderColor: 'var(--voca-border)' }}>
            {filtered.map((item) => {
              const entryWpm = computeEntryWpm(item);
              return (
                <div
                  key={item.id}
                  className="px-5 py-4 flex items-start justify-between gap-4 transition-colors"
                  style={{ borderColor: 'var(--voca-border)' }}
                >
                  <div className="min-w-0 flex-1">
                    <p className="text-sm leading-relaxed" style={{ color: 'var(--voca-text)' }}>
                      {item.text}
                    </p>
                    <div
                      className="flex flex-wrap items-center gap-3 mt-2.5 text-xs"
                      style={{ color: 'var(--voca-text-muted)' }}
                    >
                      <span>{formatRelativeTime(item.createdAt)}</span>
                      <span className="font-mono-code">{item.durationSec}s</span>
                      <span className="font-mono-code">{item.wordCount} words</span>
                      <span className="font-mono-code">{entryWpm} WPM</span>
                      <span
                        className="px-2 py-0.5 rounded-full text-xs font-mono-code"
                        style={{
                          backgroundColor: 'var(--voca-surface-subtle)',
                          color: 'var(--voca-text)',
                        }}
                      >
                        {item.language.toUpperCase()}
                      </span>
                      <span
                        className="px-2 py-0.5 rounded-full text-xs"
                        style={{
                          backgroundColor: 'var(--voca-surface-subtle)',
                          color: 'var(--voca-text-muted)',
                        }}
                      >
                        {item.modelName}
                      </span>
                      {item.targetApp && <span>{item.targetApp}</span>}
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    {item.audioFile && (
                      <>
                        <button
                          type="button"
                          onClick={() => playDictationAudio(item.audioFile!)}
                          aria-label="Play saved recording"
                          title="Play saved recording"
                          className="p-2 rounded-lg cursor-pointer transition-colors"
                          style={{
                            backgroundColor: 'var(--voca-surface-subtle)',
                            color: 'var(--voca-text-muted)',
                          }}
                        >
                          <Play size={14} />
                        </button>
                        <button
                          type="button"
                          onClick={() => retryDictation(item.id)}
                          disabled={retryingId === item.id}
                          aria-label="Retry transcription"
                          title="Retry transcription with current model"
                          className="p-2 rounded-lg cursor-pointer transition-colors disabled:opacity-50"
                          style={{
                            backgroundColor: 'var(--voca-surface-subtle)',
                            color:
                              retryingId === item.id
                                ? 'var(--voca-teal-text)'
                                : 'var(--voca-text-muted)',
                          }}
                        >
                          <RotateCcw
                            size={14}
                            className={retryingId === item.id ? 'animate-spin' : ''}
                          />
                        </button>
                      </>
                    )}
                    <button
                      type="button"
                      onClick={() => handleCopy(item.id, item.text)}
                      aria-label="Copy dictation"
                      className="p-2 rounded-lg cursor-pointer transition-colors"
                      style={{
                        backgroundColor: 'var(--voca-surface-subtle)',
                        color: copiedId === item.id ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
                      }}
                    >
                      {copiedId === item.id ? <Check size={14} /> : <Copy size={14} />}
                    </button>
                    <button
                      type="button"
                      onClick={() => deleteDictation(item.id)}
                      aria-label="Delete dictation"
                      className="p-2 rounded-lg cursor-pointer transition-colors"
                      style={{
                        backgroundColor: 'var(--voca-surface-subtle)',
                        color: 'var(--voca-text-muted)',
                      }}
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
