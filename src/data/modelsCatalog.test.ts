import { describe, expect, it } from 'vitest';
import {
  buildDefaultModelConfig,
  computeDynamicBadges,
  FALLBACK_CATALOG_ROOT,
  getCompositeScore,
  getModelLanguageScore,
  MODELS_CATALOG,
} from './modelsCatalog';

describe('modelsCatalog', () => {
  it('loads unified offline catalog with 25 runtime-ready models including Cohere Arabic and new streaming models', () => {
    expect(FALLBACK_CATALOG_ROOT.schemaVersion).toBe(1);
    expect(MODELS_CATALOG).toHaveLength(25);

    const arabic = MODELS_CATALOG.find((m) => m.id === 'cohere-transcribe-arabic-07-2026');
    expect(arabic).toBeDefined();
    expect(arabic?.supportedLanguages).toEqual(['ar', 'en']);
    expect(arabic?.capabilities.languageDetection).toBe(false);
    expect(arabic?.capabilities.streaming).toBe(false);
    expect(arabic?.capabilities.translate).toBe(false);

    const nemotron = MODELS_CATALOG.find((m) => m.id === 'nemotron-3.5-asr-streaming-0.6b');
    expect(nemotron).toBeDefined();
    expect(nemotron?.livePreview).toBe(true);
    expect(nemotron?.capabilities.languageDetection).toBe(true);
    expect(nemotron?.supportedLanguages).toContain('nb');

    const parakeetUnified = MODELS_CATALOG.find((m) => m.id === 'parakeet-unified-en-0.6b');
    expect(parakeetUnified).toBeDefined();
    expect(parakeetUnified?.livePreview).toBe(true);
    expect(parakeetUnified?.capabilities.languageDetection).toBe(false);
    expect(parakeetUnified?.supportedLanguages).toEqual(['en']);
  });

  it('builds sensible default per-model configuration', () => {
    const moonshine = MODELS_CATALOG.find((m) => m.id === 'moonshine-streaming-small')!;
    const cfg = buildDefaultModelConfig(moonshine);
    expect(cfg.livePreviewEnabled).toBe(true);
    expect(cfg.chunkLatencyMs).toBe(240);
    expect(cfg.inputLanguage).toBe('auto');

    const arabicOnly = MODELS_CATALOG.find((m) => m.id === 'cohere-transcribe-arabic-07-2026')!;
    expect(buildDefaultModelConfig(arabicOnly).inputLanguage).toBe('ar');

    const cohere2 = MODELS_CATALOG.find((m) => m.id === 'cohere-transcribe-2.0')!;
    expect(cohere2.capabilities.languageDetection).toBe(true);
    expect(buildDefaultModelConfig(cohere2).inputLanguage).toBe('auto');
  });

  it('computes hardware-aware and language-aware dynamic badges', () => {
    const cpuBadges = computeDynamicBadges(FALLBACK_CATALOG_ROOT.models, ['en'], 'cpu');
    const gpuBadges = computeDynamicBadges(FALLBACK_CATALOG_ROOT.models, ['en'], 'gpu');

    const cpuRec = Object.entries(cpuBadges).find(([, list]) => list.includes('Recommended'));
    const gpuRec = Object.entries(gpuBadges).find(([, list]) => list.includes('Recommended'));
    expect(cpuRec).toBeDefined();
    expect(gpuRec).toBeDefined();

    // CPU recommended must fit the compact tier
    const cpuRecModel = FALLBACK_CATALOG_ROOT.models.find((m) => m.id === cpuRec![0])!;
    expect(cpuRecModel.sizeMb).toBeLessThanOrEqual(900);

    // Streaming models receive Live Preview badge (respecting 2-badge cap)
    expect(gpuBadges['moonshine-streaming-small']).toContain('Live Preview');
    for (const list of Object.values(cpuBadges)) {
      expect(list.length).toBeLessThanOrEqual(2);
    }
  });

  it('highlights Cohere Transcribe 2 when Arabic is selected', () => {
    const arabicBadges = computeDynamicBadges(FALLBACK_CATALOG_ROOT.models, ['ar'], 'gpu');
    expect(arabicBadges['cohere-transcribe-2.0']).toContain('Best for Arabic');
  });

  it('provides fallback accuracy-derived scores for supported languages lacking explicit per-language scores', () => {
    const turbo = MODELS_CATALOG.find((m) => m.id === 'whisper-large-v3-turbo')!;
    const parakeetUnified = MODELS_CATALOG.find((m) => m.id === 'parakeet-unified-en-0.6b')!;

    expect(getModelLanguageScore(turbo, 'en')).toBe(turbo.scores.en);
    const expectedFallback = Math.round(turbo.benchmarks.accuracy * 0.88);
    expect(getModelLanguageScore(turbo, 'ur')).toBe(expectedFallback);
    expect(getModelLanguageScore(turbo, 'fa')).toBe(expectedFallback);
    expect(getModelLanguageScore(turbo, 'el')).toBe(expectedFallback);
    expect(getCompositeScore(turbo, ['ur', 'fa'])).toBe(expectedFallback);

    expect(getModelLanguageScore(parakeetUnified, 'ur')).toBeNull();
  });
});
