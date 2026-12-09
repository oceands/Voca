import { describe, expect, it } from 'vitest';
import { computeEntryWpm, computeInsights } from './insights';
import type { DictationEntry } from '../types/voca';

function makeEntry(overrides: Partial<DictationEntry> = {}): DictationEntry {
  return {
    id: 'dict-1',
    text: 'hello world from voca',
    createdAt: new Date().toISOString(),
    durationSec: 12,
    wordCount: 24,
    modelId: 'whisper-small',
    modelName: 'Whisper Small',
    language: 'en',
    targetApp: 'VS Code',
    ...overrides,
  };
}

describe('computeEntryWpm', () => {
  it('computes WPM accurately and guards non-positive durations', () => {
    expect(computeEntryWpm(makeEntry({ wordCount: 30, durationSec: 15 }))).toBe(120);
    expect(computeEntryWpm(makeEntry({ wordCount: 10, durationSec: 0 }))).toBe(0);
    expect(computeEntryWpm(makeEntry({ wordCount: 10, durationSec: -2 }))).toBe(0);
  });
});

describe('computeInsights', () => {
  it('handles an empty history cleanly', () => {
    const res = computeInsights([]);
    expect(res.totalWords).toBe(0);
    expect(res.wordsToday).toBe(0);
    expect(res.totalDictations).toBe(0);
    expect(res.avgWpm).toBe(0);
    expect(res.peakWpm).toBe(0);
    expect(res.currentStreakDays).toBe(0);
    expect(res.longestStreakDays).toBe(0);
    expect(res.timeSavedMinutes).toBe(0);
    expect(res.dailySeries).toHaveLength(7);
    expect(res.byModel).toEqual([]);
    expect(res.byLanguage).toEqual([]);
    expect(res.byApp).toEqual([]);
  });

  it('aggregates WPM, streaks, time saved, and model/language/app breakdowns', () => {
    const now = new Date();
    const day = (offset: number) => {
      const dt = new Date(now);
      dt.setDate(dt.getDate() - offset);
      dt.setHours(12, 0, 0, 0);
      return dt.toISOString();
    };

    const entries: DictationEntry[] = [
      makeEntry({
        id: '1',
        createdAt: day(0),
        durationSec: 20,
        wordCount: 42,
        modelId: 'whisper-small',
        modelName: 'Whisper Small',
        language: 'en',
        targetApp: 'VS Code',
      }),
      makeEntry({
        id: '2',
        createdAt: day(1),
        durationSec: 10,
        wordCount: 30,
        modelId: 'cohere-transcribe-arabic-07-2026',
        modelName: 'Cohere Transcribe Arabic',
        language: 'ar',
        targetApp: 'Slack',
      }),
      // Gap at day(2), then a 3-day streak at days 3, 4, 5
      makeEntry({ id: '3', createdAt: day(3), durationSec: 10, wordCount: 10, modelId: 'whisper-small', modelName: 'Whisper Small', language: 'en', targetApp: 'VS Code' }),
      makeEntry({ id: '4', createdAt: day(4), durationSec: 10, wordCount: 10, modelId: 'whisper-small', modelName: 'Whisper Small', language: 'en', targetApp: 'VS Code' }),
      makeEntry({ id: '5', createdAt: day(5), durationSec: 10, wordCount: 10, modelId: 'whisper-small', modelName: 'Whisper Small', language: 'en', targetApp: 'VS Code' }),
    ];

    const res = computeInsights(entries);
    expect(res.totalDictations).toBe(5);
    expect(res.totalWords).toBe(102);
    expect(res.wordsToday).toBe(42);
    expect(res.avgWpm).toBe(102); // 102 words in 60s total
    expect(res.peakWpm).toBe(180); // 30 words in 10s
    expect(res.currentStreakDays).toBe(2); // today + yesterday
    expect(res.longestStreakDays).toBe(3); // days 3,4,5
    expect(res.timeSavedMinutes).toBeGreaterThan(1.0);
    expect(res.speedMultiplier).toBeGreaterThan(2.0);
    expect(res.byModel[0].modelId).toBe('whisper-small');
    expect(res.byLanguage.map((r) => r.language)).toEqual(['en', 'ar']);
    expect(res.byApp[0]).toEqual({ app: 'VS Code', words: 72, dictations: 4 });
  });
});
