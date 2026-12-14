import catalogJson from '../../src-tauri/src/catalog/catalog.json';
import { canonicalLanguageCode, normalizeLanguageCode } from './languages';
import type {
  CatalogModel,
  CatalogRoot,
  LanguageCode,
  ModelConfig,
  ModelSpec,
  ScoreTier,
} from '../types/voca';

export const FALLBACK_CATALOG_ROOT: CatalogRoot = catalogJson as unknown as CatalogRoot;

export type ComputeTier = 'gpu' | 'cpu';

export type DynamicBadge =
  | 'Recommended'
  | 'Fastest'
  | 'Best Accuracy'
  | 'Best for Arabic'
  | 'Live Preview'
  | 'CPU Friendly';

export function catalogModelToSpec(model: CatalogModel): ModelSpec {
  const speedClamped = (Math.min(4, Math.max(1, model.speed)) as 1 | 2 | 3 | 4);
  const scores: Partial<Record<LanguageCode, number>> = {};
  for (const [rawCode, val] of Object.entries(model.scores)) {
    const code = normalizeLanguageCode(rawCode);
    if (code && typeof val === 'number') {
      scores[code] = val;
    }
  }
  const supportedLanguages: LanguageCode[] = [];
  for (const raw of model.supportedLanguages) {
    const code = normalizeLanguageCode(raw);
    if (code && !supportedLanguages.includes(code)) {
      supportedLanguages.push(code);
    }
  }

  return {
    id: model.id,
    name: model.name,
    description: model.description,
    repo: model.repo,
    engine: model.engine as ModelSpec['engine'],
    license: model.license,
    nativeEngineReady: model.runtimeReady,
    speed: speedClamped,
    sizeLabel: model.sizeLabel,
    sizeMb: model.sizeMb,
    supportedLanguages,
    scores,
    benchmarks: model.benchmarks,
    capabilities: model.capabilities,
    livePreview: model.capabilities.streaming,
    translates: model.capabilities.translate,
    downloadFileName: model.files[0]?.name,
    sha256: model.files[0]?.sha256 ?? undefined,
    files: model.files,
    defaultParams: {
      computeDevice: (model.defaultParams.computeDevice as 'auto' | 'gpu' | 'cpu') ?? 'auto',
      quantization: (model.defaultParams.quantization as 'Q4_K_M' | 'Q8_0' | 'FP16') ?? undefined,
      beamSize: model.defaultParams.beamSize ?? undefined,
      temperature: model.defaultParams.temperature ?? undefined,
      chunkLatencyMs: model.defaultParams.chunkLatencyMs ?? undefined,
      cpuThreads: model.defaultParams.cpuThreads ?? undefined,
      decodingStrategy: (model.defaultParams.decodingStrategy as 'greedy' | 'beam') ?? undefined,
      itn: model.defaultParams.itn ?? undefined,
      wordTimestamps: model.defaultParams.wordTimestamps ?? undefined,
      smartPunctuation: model.defaultParams.smartPunctuation ?? undefined,
    },
  };
}

export const MODELS_CATALOG: ModelSpec[] = FALLBACK_CATALOG_ROOT.models.map(catalogModelToSpec);

export function getModelById(models: ModelSpec[], modelId: string): ModelSpec | undefined {
  return models.find((m) => m.id === modelId);
}

export function buildDefaultModelConfig(model: ModelSpec): ModelConfig {
  const dp = model.defaultParams;
  return {
    computeDevice: dp.computeDevice ?? 'auto',
    inputLanguage: model.capabilities.languageDetection
      ? 'auto'
      : model.supportedLanguages[0] ?? 'auto',
    translateToEnglish: false,
    livePreviewEnabled: Boolean(model.capabilities.streaming),
    chunkLatencyMs: dp.chunkLatencyMs ?? 240,
    quantization: dp.quantization ?? 'Q4_K_M',
    smartPunctuation: dp.smartPunctuation ?? true,
    stylePrompt: '',
    beamSize: dp.beamSize ?? 2,
    temperature: dp.temperature ?? 0.0,
    initialPrompt: '',
    vadFilter: true,
    decodingStrategy: dp.decodingStrategy ?? 'greedy',
    itn: dp.itn ?? true,
    wordTimestamps: dp.wordTimestamps ?? false,
    cpuThreads: dp.cpuThreads ?? 4,
  };
}

export function getEngineLabel(engine: ModelSpec['engine']): string {
  switch (engine) {
    case 'audio-llm':
      return 'Audio-LLM';
    case 'whisper-ggml':
      return 'Whisper GGUF';
    case 'onnx-tdt':
      return 'TDT / Streaming';
    case 'onnx-ctc':
      return 'CTC / Encoder';
  }
}

export function getScoreTier(score: number): ScoreTier {
  if (score >= 90) return 'studio';
  if (score >= 78) return 'strong';
  if (score >= 62) return 'usable';
  return 'limited';
}

type ScorableModel = Pick<ModelSpec, 'supportedLanguages' | 'scores' | 'benchmarks'>;

export function hasExplicitLanguageScore(model: Pick<ScorableModel, 'scores'>, rawLang: LanguageCode): boolean {
  const canon = canonicalLanguageCode(rawLang);
  return typeof model.scores[canon] === 'number' || typeof model.scores[rawLang] === 'number';
}

export function getModelLanguageScore(model: ScorableModel, rawLang: LanguageCode): number | null {
  const canon = canonicalLanguageCode(rawLang);
  if (!canon) return null;
  const explicit = model.scores[canon] ?? model.scores[rawLang];
  if (typeof explicit === 'number') {
    return explicit;
  }
  const isSupported = model.supportedLanguages.some(
    (s) => canonicalLanguageCode(s) === canon
  );
  if (isSupported) {
    return Math.round(model.benchmarks.accuracy * 0.88);
  }
  return null;
}

export function getCompositeScore(model: ScorableModel, langs: LanguageCode[]): number | null {
  const values = langs
    .map((code) => getModelLanguageScore(model, code))
    .filter((v): v is number => typeof v === 'number');
  if (values.length === 0) return null;
  const avg = values.reduce((sum, val) => sum + val, 0) / values.length;
  return Math.round(avg);
}

export function getCoverageCount(model: Pick<ScorableModel, 'supportedLanguages'>, langs: LanguageCode[]): number {
  const supported = new Set(model.supportedLanguages.map((s) => canonicalLanguageCode(s)));
  return langs.filter((code) => supported.has(canonicalLanguageCode(code))).length;
}

type BadgeCandidateModel = Pick<
  CatalogModel,
  'id' | 'speed' | 'sizeMb' | 'supportedLanguages' | 'scores' | 'benchmarks' | 'capabilities'
>;

function normalizeRequestedLangs(selectedLanguages: string[]): string[] {
  const out: string[] = [];
  for (const raw of selectedLanguages) {
    const trimmed = raw.trim();
    if (!trimmed || trimmed.toLowerCase() === 'auto') continue;
    const norm = normalizeLanguageCode(trimmed) ?? canonicalLanguageCode(trimmed);
    if (norm && !out.includes(norm)) out.push(norm);
  }
  return out;
}

function modelMatchesAllLangs(model: BadgeCandidateModel, langs: string[]): boolean {
  if (langs.length === 0) return true;
  const supported = new Set(model.supportedLanguages.map((l) => canonicalLanguageCode(l)));
  return langs.every((l) => supported.has(canonicalLanguageCode(l)));
}

function avgLangScore(model: BadgeCandidateModel, langs: string[]): number {
  if (langs.length === 0) return model.benchmarks.accuracy;
  const vals = langs
    .map((l) => getModelLanguageScore(model, l))
    .filter((v): v is number => typeof v === 'number');
  if (vals.length === 0) return model.benchmarks.accuracy;
  return vals.reduce((sum, v) => sum + v, 0) / vals.length;
}

/**
 * Computes hardware- and language-aware badges at runtime for each catalog model.
 * Caps badges at 2 per model so the table stays scannable.
 */
export function computeDynamicBadges(
  models: BadgeCandidateModel[],
  selectedLanguages: string[],
  computeTier: ComputeTier
): Record<string, DynamicBadge[]> {
  const badges: Record<string, DynamicBadge[]> = {};
  for (const m of models) {
    badges[m.id] = [];
  }
  if (models.length === 0) return badges;

  const langs = normalizeRequestedLangs(selectedLanguages);
  const fullMatches = models.filter((m) => modelMatchesAllLangs(m, langs));
  const pool = fullMatches.length > 0 ? fullMatches : models;

  const pushBadge = (id: string, badge: DynamicBadge) => {
    const list = badges[id];
    if (!list || list.includes(badge) || list.length >= 2) return;
    list.push(badge);
  };

  // 1. Recommended model for selected languages + compute tier
  const tierEligible =
    computeTier === 'cpu'
      ? pool.filter((m) => m.sizeMb <= 900)
      : pool;
  const recPool = tierEligible.length > 0 ? tierEligible : pool;

  const recommended = [...recPool].sort((a, b) => {
    const accA = avgLangScore(a, langs);
    const accB = avgLangScore(b, langs);
    const scoreA =
      computeTier === 'gpu'
        ? accA * 0.65 + a.benchmarks.multilingual * 0.15 + a.benchmarks.speed * 0.2
        : accA * 0.4 + a.benchmarks.speed * 0.3 + a.benchmarks.efficiency * 0.3;
    const scoreB =
      computeTier === 'gpu'
        ? accB * 0.65 + b.benchmarks.multilingual * 0.15 + b.benchmarks.speed * 0.2
        : accB * 0.4 + b.benchmarks.speed * 0.3 + b.benchmarks.efficiency * 0.3;
    return scoreB - scoreA || a.sizeMb - b.sizeMb;
  })[0];
  if (recommended) {
    pushBadge(recommended.id, 'Recommended');
  }

  // 2. Best for Arabic when Arabic is among selected languages
  if (langs.some((l) => l.toLowerCase() === 'ar')) {
    const arabicSpecial =
      pool.find((m) => m.id === 'cohere-transcribe-2.0') ??
      pool.find((m) => m.id === 'cohere-transcribe-arabic-07-2026');
    if (arabicSpecial) {
      pushBadge(arabicSpecial.id, 'Best for Arabic');
    }
  }

  // 3. Fastest compatible model
  const fastest = [...pool].sort(
    (a, b) =>
      b.benchmarks.speed - a.benchmarks.speed ||
      b.speed - a.speed ||
      a.sizeMb - b.sizeMb
  )[0];
  if (fastest) {
    pushBadge(fastest.id, 'Fastest');
  }

  // 4. Best Accuracy among compatible models
  const mostAccurate = [...pool].sort(
    (a, b) =>
      avgLangScore(b, langs) - avgLangScore(a, langs) ||
      b.benchmarks.accuracy - a.benchmarks.accuracy
  )[0];
  if (mostAccurate) {
    pushBadge(mostAccurate.id, 'Best Accuracy');
  }

  // 5. Capability / hardware tier highlights (respecting max 2 badges)
  for (const m of models) {
    if (m.capabilities.streaming) {
      pushBadge(m.id, 'Live Preview');
    }
    if (computeTier === 'cpu' && m.sizeMb <= 485 && m.benchmarks.efficiency >= 85) {
      pushBadge(m.id, 'CPU Friendly');
    }
  }

  return badges;
}
