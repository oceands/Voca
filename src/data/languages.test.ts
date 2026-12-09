import { describe, expect, it } from 'vitest';
import {
  ALL_SPOKEN_LANGUAGES,
  canonicalLanguageCode,
  getLanguageMeta,
  LANGUAGES,
  normalizeLanguageCode,
  searchLanguages,
} from './languages';

describe('spoken languages registry', () => {
  it('derives 100+ unique spoken languages dynamically from the model catalog', () => {
    expect(ALL_SPOKEN_LANGUAGES.length).toBeGreaterThanOrEqual(100);
    expect(Object.keys(LANGUAGES).length).toBe(ALL_SPOKEN_LANGUAGES.length);
  });

  it('canonicalizes regional tags and legacy ISO aliases while preserving zh-TW', () => {
    expect(canonicalLanguageCode('en-US')).toBe('en');
    expect(canonicalLanguageCode('ar-AR')).toBe('ar');
    expect(canonicalLanguageCode('hi-IN')).toBe('hi');
    expect(canonicalLanguageCode('pt-BR')).toBe('pt');
    expect(canonicalLanguageCode('zh-TW')).toBe('zh-TW');
    expect(canonicalLanguageCode('zh_Hant')).toBe('zh-TW');
    expect(canonicalLanguageCode('no')).toBe('nb');
    expect(canonicalLanguageCode('nb-NO')).toBe('nb');
    expect(canonicalLanguageCode('tl')).toBe('fil');
    expect(canonicalLanguageCode('fil-PH')).toBe('fil');
    expect(canonicalLanguageCode('jw')).toBe('jv');
    expect(canonicalLanguageCode('iw')).toBe('he');

    expect(normalizeLanguageCode('ur')).toBe('ur');
    expect(normalizeLanguageCode('fa-IR')).toBe('fa');
    expect(normalizeLanguageCode('tl')).toBe('fil');
    expect(normalizeLanguageCode('zh-TW')).toBe('zh-TW');
  });

  it('marks RTL spoken languages accurately', () => {
    for (const code of ['ar', 'he', 'fa', 'ur', 'ps', 'sd', 'yi']) {
      expect(getLanguageMeta(code).direction).toBe('rtl');
    }
    expect(getLanguageMeta('en').direction).toBeUndefined();
    expect(getLanguageMeta('nb').name).toBe('Norwegian');
    expect(getLanguageMeta('zh-TW').name).toBe('Traditional Chinese');
  });

  it('finds languages by alias, native endonym, and prefix-first ranking', () => {
    expect(searchLanguages('farsi')[0]?.code).toBe('fa');
    expect(searchLanguages('cantonese')[0]?.code).toBe('yue');
    expect(searchLanguages('tagalog')[0]?.code).toBe('fil');
    expect(searchLanguages('urdu')[0]?.code).toBe('ur');
    expect(searchLanguages('norwegian')[0]?.code).toBe('nb');
    expect(searchLanguages('粵語')[0]?.code).toBe('yue');
    expect(searchLanguages('العربية')[0]?.code).toBe('ar');
  });
});
