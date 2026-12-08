import type { DictationEntry } from '../types/voca';

export interface DailyInsightPoint {
  dateKey: string;
  label: string;
  words: number;
  dictations: number;
  avgWpm: number;
  active: boolean;
}

export interface ModelInsightRow {
  modelId: string;
  modelName: string;
  words: number;
  dictations: number;
  avgWpm: number;
  sharePct: number;
}

export interface LanguageInsightRow {
  language: string;
  words: number;
  dictations: number;
  sharePct: number;
}

export interface AppInsightRow {
  app: string;
  words: number;
  dictations: number;
}

export interface VocaInsights {
  totalWords: number;
  wordsToday: number;
  totalDictations: number;
  totalDurationSec: number;
  avgWpm: number;
  peakWpm: number;
  avgWordsPerDictation: number;
  currentStreakDays: number;
  longestStreakDays: number;
  timeSavedMinutes: number;
  speedMultiplier: number;
  dailySeries: DailyInsightPoint[];
  byModel: ModelInsightRow[];
  byLanguage: LanguageInsightRow[];
  byApp: AppInsightRow[];
}

const TYPING_BASELINE_WPM = 42;

function toLocalDateKey(date: Date): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

function addDays(date: Date, delta: number): Date {
  const next = new Date(date);
  next.setDate(next.getDate() + delta);
  return next;
}

export function computeEntryWpm(entry: DictationEntry): number {
  if (entry.durationSec <= 0) return 0;
  return Math.round((entry.wordCount / entry.durationSec) * 60);
}

export function computeInsights(dictations: DictationEntry[]): VocaInsights {
  const totalDictations = dictations.length;
  const totalWords = dictations.reduce((sum, d) => sum + d.wordCount, 0);
  const totalDurationSec = dictations.reduce((sum, d) => sum + d.durationSec, 0);

  const avgWpm =
    totalDurationSec > 0 ? Math.round((totalWords / totalDurationSec) * 60) : 0;
  const peakWpm = dictations.reduce((max, d) => Math.max(max, computeEntryWpm(d)), 0);
  const avgWordsPerDictation =
    totalDictations > 0 ? Math.round(totalWords / totalDictations) : 0;

  const typingMinutes = totalWords / TYPING_BASELINE_WPM;
  const speakingMinutes = totalDurationSec / 60;
  const timeSavedMinutes = Math.max(0, Number((typingMinutes - speakingMinutes).toFixed(1)));
  const speedMultiplier =
    avgWpm > 0 ? Number((avgWpm / TYPING_BASELINE_WPM).toFixed(1)) : 0;

  // Group by local calendar day
  const dayMap = new Map<string, { words: number; dictations: number; durationSec: number }>();
  for (const item of dictations) {
    const dt = new Date(item.createdAt);
    if (Number.isNaN(dt.getTime())) continue;
    const key = toLocalDateKey(dt);
    const cur = dayMap.get(key) ?? { words: 0, dictations: 0, durationSec: 0 };
    cur.words += item.wordCount;
    cur.dictations += 1;
    cur.durationSec += item.durationSec;
    dayMap.set(key, cur);
  }

  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const todayKey = toLocalDateKey(today);
  const wordsToday = dayMap.get(todayKey)?.words ?? 0;

  // Current streak (consecutive days ending today, or ending yesterday if none today yet)
  let currentStreakDays = 0;
  let cursor = dayMap.has(todayKey) ? today : addDays(today, -1);
  while (dayMap.has(toLocalDateKey(cursor))) {
    currentStreakDays += 1;
    cursor = addDays(cursor, -1);
  }

  // Longest streak across all recorded days
  const sortedKeys = Array.from(dayMap.keys()).sort();
  let longestStreakDays = 0;
  let run = 0;
  let prevDate: Date | null = null;
  for (const key of sortedKeys) {
    const [y, m, d] = key.split('-').map(Number);
    const dt = new Date(y, m - 1, d);
    if (prevDate) {
      const diffDays = Math.round((dt.getTime() - prevDate.getTime()) / 86400000);
      run = diffDays === 1 ? run + 1 : 1;
    } else {
      run = 1;
    }
    if (run > longestStreakDays) longestStreakDays = run;
    prevDate = dt;
  }

  // Last 7 days series (oldest -> today)
  const dailySeries: DailyInsightPoint[] = [];
  for (let offset = -6; offset <= 0; offset++) {
    const dt = addDays(today, offset);
    const key = toLocalDateKey(dt);
    const bucket = dayMap.get(key);
    const words = bucket?.words ?? 0;
    const count = bucket?.dictations ?? 0;
    const dur = bucket?.durationSec ?? 0;
    const dayWpm = dur > 0 ? Math.round((words / dur) * 60) : 0;
    const label =
      offset === 0
        ? 'Today'
        : dt.toLocaleDateString(undefined, { weekday: 'short' });
    dailySeries.push({
      dateKey: key,
      label,
      words,
      dictations: count,
      avgWpm: dayWpm,
      active: count > 0,
    });
  }

  // Model breakdown
  const modelMap = new Map<
    string,
    { modelId: string; modelName: string; words: number; dictations: number; durationSec: number }
  >();
  for (const item of dictations) {
    const cur = modelMap.get(item.modelId) ?? {
      modelId: item.modelId,
      modelName: item.modelName,
      words: 0,
      dictations: 0,
      durationSec: 0,
    };
    cur.words += item.wordCount;
    cur.dictations += 1;
    cur.durationSec += item.durationSec;
    modelMap.set(item.modelId, cur);
  }
  const byModel: ModelInsightRow[] = Array.from(modelMap.values())
    .map((m) => ({
      modelId: m.modelId,
      modelName: m.modelName,
      words: m.words,
      dictations: m.dictations,
      avgWpm: m.durationSec > 0 ? Math.round((m.words / m.durationSec) * 60) : 0,
      sharePct: totalWords > 0 ? Math.round((m.words / totalWords) * 100) : 0,
    }))
    .sort((a, b) => b.words - a.words);

  // Language breakdown
  const langMap = new Map<string, { words: number; dictations: number }>();
  for (const item of dictations) {
    const lang = item.language || 'EN';
    const cur = langMap.get(lang) ?? { words: 0, dictations: 0 };
    cur.words += item.wordCount;
    cur.dictations += 1;
    langMap.set(lang, cur);
  }
  const byLanguage: LanguageInsightRow[] = Array.from(langMap.entries())
    .map(([language, v]) => ({
      language,
      words: v.words,
      dictations: v.dictations,
      sharePct: totalWords > 0 ? Math.round((v.words / totalWords) * 100) : 0,
    }))
    .sort((a, b) => b.words - a.words);

  // Target app breakdown
  const appMap = new Map<string, { words: number; dictations: number }>();
  for (const item of dictations) {
    const app = item.targetApp || 'Voca Desktop';
    const cur = appMap.get(app) ?? { words: 0, dictations: 0 };
    cur.words += item.wordCount;
    cur.dictations += 1;
    appMap.set(app, cur);
  }
  const byApp: AppInsightRow[] = Array.from(appMap.entries())
    .map(([app, v]) => ({
      app,
      words: v.words,
      dictations: v.dictations,
    }))
    .sort((a, b) => b.words - a.words);

  return {
    totalWords,
    wordsToday,
    totalDictations,
    totalDurationSec,
    avgWpm,
    peakWpm,
    avgWordsPerDictation,
    currentStreakDays,
    longestStreakDays,
    timeSavedMinutes,
    speedMultiplier,
    dailySeries,
    byModel,
    byLanguage,
    byApp,
  };
}
