import React, { useMemo, useState } from 'react';
import { Flame, Gauge, Mic, Timer } from 'lucide-react';
import { SectionPanel } from '../components/SettingsPrimitives';
import { computeInsights } from '../lib/insights';
import { useHistoryStore } from '../stores/historyStore';
import { usePipelineStore } from '../stores/pipelineStore';
import { useSettingsStore } from '../stores/settingsStore';

export const InsightsView: React.FC = () => {
  const dictations = useHistoryStore((s) => s.dictations);
  const startDictation = usePipelineStore((s) => s.startDictation);
  const pipelineState = usePipelineStore((s) => s.pipelineState);
  const setActiveNav = useSettingsStore((s) => s.setActiveNav);
  const insights = useMemo(() => computeInsights(dictations), [dictations]);
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  const maxDayWords = Math.max(
    1,
    ...insights.dailySeries.map((day) => day.words)
  );
  const activePoint =
    hoveredIdx !== null
      ? insights.dailySeries[hoveredIdx]
      : insights.dailySeries[insights.dailySeries.length - 1];

  return (
    <div className="flex flex-col gap-6">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1
            className="font-display text-4xl leading-tight tracking-[-0.02em]"
            style={{ color: 'var(--voca-text)' }}
          >
            Insights
          </h1>
          <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
            Your speaking pace, daily streak, total words dictated, and local model breakdown.
          </p>
        </div>

        <button
          type="button"
          onClick={() => {
            if (pipelineState === 'idle') startDictation();
            setActiveNav('home');
          }}
          className="inline-flex items-center gap-2 px-4 py-2 rounded-xl text-sm font-semibold cursor-pointer"
          style={{ backgroundColor: 'var(--voca-teal)', color: '#0B0C0F' }}
        >
          <Mic size={15} />
          <span>Start Dictating</span>
        </button>
      </div>

      {/* 4-Column KPI Strip (single flat container divided cleanly) */}
      <div
        className="grid grid-cols-2 lg:grid-cols-4 rounded-2xl overflow-hidden"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
        }}
      >
        <div
          className="px-5 py-4"
          style={{ borderRight: '1px solid var(--voca-border)' }}
        >
          <div className="text-xs font-medium" style={{ color: 'var(--voca-text-muted)' }}>
            Total Words Dictated
          </div>
          <div
            className="text-2xl font-semibold font-mono-code mt-1"
            style={{ color: 'var(--voca-text)' }}
          >
            {insights.totalWords.toLocaleString()}
          </div>
          <div className="text-xs mt-1" style={{ color: 'var(--voca-teal-text)' }}>
            {insights.wordsToday} words today
          </div>
        </div>

        <div
          className="px-5 py-4"
          style={{ borderRight: '1px solid var(--voca-border)' }}
        >
          <div
            className="flex items-center gap-1.5 text-xs font-medium"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <Gauge size={13} />
            <span>Words Per Minute</span>
          </div>
          <div
            className="text-2xl font-semibold font-mono-code mt-1"
            style={{ color: 'var(--voca-text)' }}
          >
            {insights.avgWpm} <span className="text-xs font-normal">WPM</span>
          </div>
          <div className="text-xs mt-1" style={{ color: 'var(--voca-text-muted)' }}>
            Peak: {insights.peakWpm} WPM
          </div>
        </div>

        <div
          className="px-5 py-4"
          style={{ borderRight: '1px solid var(--voca-border)' }}
        >
          <div
            className="flex items-center gap-1.5 text-xs font-medium"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <Flame size={13} style={{ color: 'var(--voca-rose-text)' }} />
            <span>Current Streak</span>
          </div>
          <div
            className="text-2xl font-semibold font-mono-code mt-1"
            style={{ color: 'var(--voca-text)' }}
          >
            {insights.currentStreakDays}{' '}
            <span className="text-xs font-normal">
              {insights.currentStreakDays === 1 ? 'day' : 'days'}
            </span>
          </div>
          <div className="text-xs mt-1" style={{ color: 'var(--voca-text-muted)' }}>
            Best streak: {insights.longestStreakDays} days
          </div>
        </div>

        <div className="px-5 py-4">
          <div
            className="flex items-center gap-1.5 text-xs font-medium"
            style={{ color: 'var(--voca-text-muted)' }}
          >
            <Timer size={13} />
            <span>Time Saved vs. Typing</span>
          </div>
          <div
            className="text-2xl font-semibold font-mono-code mt-1"
            style={{ color: 'var(--voca-text)' }}
          >
            {insights.timeSavedMinutes} <span className="text-xs font-normal">min</span>
          </div>
          <div className="text-xs mt-1" style={{ color: 'var(--voca-teal-text)' }}>
            {insights.speedMultiplier}x faster than 42 WPM
          </div>
        </div>
      </div>

      {/* 7-Day Volume & Streak Activity */}
      <SectionPanel
        title="Last 7 Days"
        description="Daily words dictated and average speaking pace."
        rightSlot={
          activePoint && (
            <div className="flex items-center gap-3 text-xs font-mono-code">
              <span style={{ color: 'var(--voca-text)' }}>
                {activePoint.label}: {activePoint.words} words
              </span>
              <span style={{ color: 'var(--voca-text-muted)' }}>
                {activePoint.dictations} sessions
              </span>
              <span style={{ color: 'var(--voca-teal-text)' }}>
                {activePoint.avgWpm} WPM
              </span>
            </div>
          )
        }
      >
        <div className="px-5 py-5">
          <div className="grid grid-cols-7 gap-3 items-end h-44 pt-4">
            {insights.dailySeries.map((day, idx) => {
              const pct = day.words > 0 ? Math.max(10, Math.round((day.words / maxDayWords) * 100)) : 4;
              const isToday = idx === insights.dailySeries.length - 1;
              const isHighlighted = hoveredIdx === idx || (hoveredIdx === null && isToday);
              return (
                <button
                  key={day.dateKey}
                  type="button"
                  onMouseEnter={() => setHoveredIdx(idx)}
                  onMouseLeave={() => setHoveredIdx(null)}
                  onFocus={() => setHoveredIdx(idx)}
                  onBlur={() => setHoveredIdx(null)}
                  className="flex flex-col items-center justify-end gap-2 h-full cursor-pointer group outline-none"
                >
                  <span
                    className="font-mono-code text-xs"
                    style={{
                      color:
                        day.words > 0 ? 'var(--voca-text-muted)' : 'var(--voca-text-subtle)',
                    }}
                  >
                    {day.words > 0 ? day.words : '0'}
                  </span>
                  <div className="w-full max-w-[44px] flex-1 flex items-end">
                    <div
                      className="w-full rounded-lg transition-all duration-200"
                      style={{
                        height: `${pct}%`,
                        backgroundColor:
                          day.words === 0
                            ? 'var(--voca-surface-subtle)'
                            : isToday
                              ? 'var(--voca-rose)'
                              : 'var(--voca-teal)',
                        opacity: isHighlighted || day.words === 0 ? 1 : 0.78,
                      }}
                    />
                  </div>
                  <div className="flex flex-col items-center gap-1">
                    <span
                      className="text-xs font-medium"
                      style={{
                        color: isToday ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                      }}
                    >
                      {day.label}
                    </span>
                    <span
                      className="w-1.5 h-1.5 rounded-full"
                      title={day.active ? 'Streak day active' : 'No dictations'}
                      style={{
                        backgroundColor: day.active
                          ? isToday
                            ? 'var(--voca-rose)'
                            : 'var(--voca-teal)'
                          : 'var(--voca-border-strong)',
                      }}
                    />
                  </div>
                </button>
              );
            })}
          </div>
        </div>
      </SectionPanel>

      {/* Model Usage Breakdown */}
      <SectionPanel
        title="Model Performance &amp; Usage"
        description={`Across ${insights.totalDictations} total dictations (${insights.avgWordsPerDictation} avg words per capture).`}
      >
        {insights.byModel.length === 0 ? (
          <div className="px-5 py-8 text-sm" style={{ color: 'var(--voca-text-muted)' }}>
            No dictations recorded yet. Start dictating to see per-model word counts and WPM.
          </div>
        ) : (
          insights.byModel.map((row) => (
            <div
              key={row.modelId}
              className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-4"
            >
              <div className="min-w-[190px] flex-1">
                <div className="flex items-center justify-between text-sm font-medium">
                  <span style={{ color: 'var(--voca-text)' }}>{row.modelName}</span>
                  <span className="font-mono-code text-xs" style={{ color: 'var(--voca-text-muted)' }}>
                    {row.words} words ({row.sharePct}%)
                  </span>
                </div>
                <div
                  className="w-full h-1.5 rounded-full mt-2 overflow-hidden"
                  style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
                >
                  <div
                    className="h-full rounded-full"
                    style={{
                      width: `${Math.max(4, row.sharePct)}%`,
                      backgroundColor: 'var(--voca-teal)',
                    }}
                  />
                </div>
              </div>

              <div className="flex items-center gap-4 text-xs font-mono-code shrink-0">
                <span style={{ color: 'var(--voca-text-muted)' }}>
                  {row.dictations} {row.dictations === 1 ? 'session' : 'sessions'}
                </span>
                <span
                  className="px-2.5 py-1 rounded-full"
                  style={{
                    backgroundColor: 'var(--voca-surface-subtle)',
                    color: 'var(--voca-teal-text)',
                  }}
                >
                  {row.avgWpm} WPM
                </span>
              </div>
            </div>
          ))
        )}
      </SectionPanel>

      {/* Languages & Apps Two-Column Summary */}
      <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
        <SectionPanel title="Languages Dictated">
          {insights.byLanguage.length === 0 ? (
            <div className="px-5 py-6 text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              No language data yet.
            </div>
          ) : (
            insights.byLanguage.map((row) => (
              <div key={row.language} className="px-5 py-3 flex items-center justify-between">
                <div className="flex items-center gap-2.5">
                  <span
                    className="font-mono-code text-xs font-semibold px-2 py-0.5 rounded"
                    style={{
                      backgroundColor: 'var(--voca-surface-subtle)',
                      color: 'var(--voca-text)',
                    }}
                  >
                    {row.language.toUpperCase()}
                  </span>
                  <span className="text-xs" style={{ color: 'var(--voca-text-muted)' }}>
                    {row.dictations} {row.dictations === 1 ? 'dictation' : 'dictations'}
                  </span>
                </div>
                <span className="font-mono-code text-xs" style={{ color: 'var(--voca-teal-text)' }}>
                  {row.words} words ({row.sharePct}%)
                </span>
              </div>
            ))
          )}
        </SectionPanel>

        <SectionPanel title="Apps &amp; Contexts">
          {insights.byApp.length === 0 ? (
            <div className="px-5 py-6 text-xs" style={{ color: 'var(--voca-text-muted)' }}>
              No target app data yet.
            </div>
          ) : (
            insights.byApp.map((row) => (
              <div key={row.app} className="px-5 py-3 flex items-center justify-between">
                <span className="text-sm font-medium" style={{ color: 'var(--voca-text)' }}>
                  {row.app}
                </span>
                <span className="font-mono-code text-xs" style={{ color: 'var(--voca-text-muted)' }}>
                  {row.words} words · {row.dictations}x
                </span>
              </div>
            ))
          )}
        </SectionPanel>
      </div>
    </div>
  );
};
