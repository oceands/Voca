import { describe, expect, it } from 'vitest';
import {
  buildDefaultModelConfig,
  computeDynamicBadges,
  FALLBACK_CATALOG_ROOT,
  MODELS_CATALOG,
} from './modelsCatalog';

describe('modelsCatalog', () => {
  it('loads unified offline catalog with 22 runtime-ready models including Cohere Arabic', () => {
    expect(FALLBACK_CATALOG_ROOT.schemaVersion).toBe(1);
    expect(MODELS_CATALOG).toHaveLength(22);

    const arabic = MODELS_CATALOG.find((m) => m.id === 'cohere-transcribe-arabic-07-2026');
    expect(arabic).toBeDefined();
    expect(arabic?.supportedLanguages).toEqual(['ar', 'en']);
    expect(arabic?.capabilities.languageDetection).toBe(false);
    expect(arabic?.capabilities.streaming).toBe(false);
    expect(arabic?.capabilities.translate).toBe(false);
  });

  it('builds sensible default per-model configuration', () => {
    const moonshine = MODELS_CATALOG.find((m) => m.id === 'moonshine-streaming-small')!;
    const cfg = buildDefaultModelConfig(moonshine);
    expect(cfg.livePreviewEnabled).toBe(true);
    expect(cfg.chunkLatencyMs).toBe(240);
    expect(cfg.inputLanguage).toBe('auto');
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

  it('highlights Cohere Transcribe Arabic when Arabic is selected', () => {
    const arabicBadges = computeDynamicBadges(FALLBACK_CATALOG_ROOT.models, ['ar'], 'gpu');
    expect(arabicBadges['cohere-transcribe-arabic-07-2026']).toContain('Best for Arabic');
  });
});
