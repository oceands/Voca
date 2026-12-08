import modelsRegistry from '../../models-registry.json';
import type { LanguageCode, ModelSpec, ScoreTier } from '../types/voca';

const EUROPEAN_25: LanguageCode[] = [
  'en', 'es', 'fr', 'de', 'it', 'pt', 'pl', 'nl', 'sv', 'da', 'cs', 'bg', 'uk', 'ru', 'ca', 'hu',
];

const WHISPER_ALL_29: LanguageCode[] = [
  'en', 'zh', 'zh-TW', 'es', 'fr', 'de', 'ja', 'ko', 'vi', 'pl', 'it', 'ru', 'uk', 'pt',
  'cs', 'tr', 'ar', 'he', 'sv', 'bg', 'nl', 'ne', 'hi', 'da', 'ca', 'id', 'th', 'hu', 'hy',
];

/**
 * Original Voca Resonance Scores (0–100) across supported languages:
 *   90–100  Studio   — high punctuation accuracy, mixed-accent resilience, low WER
 *   78–89   Strong   — reliable everyday dictation with clean formatting
 *   62–77   Usable   — solid draft capture; occasional casing/proper-noun edits
 *   < 62    Limited  — fallback only or domain-specialized
 */
export const RAW_MODELS_CATALOG: ModelSpec[] = [
  {
    id: 'qwen3-asr-0.6b',
    name: 'Qwen3-ASR 0.6B',
    description: 'Balanced multilingual audio-LLM tuned for Chinese, Asian languages, and bilingual English.',
    badge: 'Recommended',
    livePreview: false,
    translates: false,
    scores: {
      en: 91, zh: 96, 'zh-TW': 94, ja: 91, ko: 89, es: 82, fr: 81, de: 80, it: 79,
      pt: 78, vi: 82, id: 80, th: 77, hi: 72, ar: 75, ru: 79,
    },
    supportedLanguages: [
      'en', 'zh', 'zh-TW', 'ja', 'ko', 'es', 'fr', 'de', 'it', 'pt', 'vi', 'id', 'th', 'hi', 'ar', 'ru',
    ],
    speed: 4,
    sizeLabel: '811 MB',
    sizeMb: 811,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'auto', quantization: 'Q8_0', smartPunctuation: true },
  },
  {
    id: 'moonshine-streaming-small',
    name: 'Moonshine Streaming Small',
    description: 'Fast English streaming model with live text preview directly inside the dictation pill.',
    badge: 'Faster',
    livePreview: true,
    translates: false,
    scores: { en: 90 },
    supportedLanguages: ['en'],
    speed: 4,
    sizeLabel: '189 MB',
    sizeMb: 189,
    engine: 'onnx-tdt',
    defaultParams: {
      computeDevice: 'auto',
      chunkLatencyMs: 240,
      decodingStrategy: 'greedy',
      itn: true,
      cpuThreads: 4,
    },
  },
  {
    id: 'moonshine-streaming-tiny',
    name: 'Moonshine Streaming Tiny',
    description: 'Featherweight 48 MB English streaming model built for instant live-preview capture.',
    badge: 'Faster',
    livePreview: true,
    translates: false,
    scores: { en: 85 },
    supportedLanguages: ['en'],
    speed: 4,
    sizeLabel: '48 MB',
    sizeMb: 48,
    engine: 'onnx-tdt',
    defaultParams: {
      computeDevice: 'auto',
      chunkLatencyMs: 200,
      decodingStrategy: 'greedy',
      itn: true,
      cpuThreads: 4,
    },
  },
  {
    id: 'moonshine-streaming-medium',
    name: 'Moonshine Streaming Medium',
    description: 'Higher-capacity streaming English recognizer with crisp phrasing and live pill preview.',
    livePreview: true,
    translates: false,
    scores: { en: 93 },
    supportedLanguages: ['en'],
    speed: 4,
    sizeLabel: '282 MB',
    sizeMb: 282,
    engine: 'onnx-tdt',
    defaultParams: {
      computeDevice: 'auto',
      chunkLatencyMs: 240,
      decodingStrategy: 'greedy',
      itn: true,
      cpuThreads: 4,
    },
  },
  {
    id: 'qwen3-asr-1.7b',
    name: 'Qwen3-ASR 1.7B',
    description: 'High-capacity audio-LLM delivering crisp punctuation across English, Hindi, and Asian languages.',
    badge: 'More accurate',
    livePreview: false,
    translates: false,
    scores: {
      en: 96, zh: 97, 'zh-TW': 95, ja: 95, ko: 93, hi: 85, es: 90, fr: 89, de: 89,
      it: 88, pt: 88, vi: 87, id: 86, th: 83, ar: 82, ru: 86,
    },
    supportedLanguages: [
      'en', 'zh', 'zh-TW', 'ja', 'ko', 'hi', 'es', 'fr', 'de', 'it', 'pt', 'vi', 'id', 'th', 'ar', 'ru',
    ],
    speed: 2,
    sizeLabel: '2.0 GB',
    sizeMb: 2084,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'gpu', quantization: 'Q8_0', smartPunctuation: true },
  },
  {
    id: 'whisper-large-v3-turbo',
    name: 'Whisper Large v3 Turbo',
    description: 'Pruned Whisper flagship with strong global accuracy across nearly all languages on GPU.',
    livePreview: false,
    translates: false,
    scores: {
      en: 93, zh: 86, 'zh-TW': 85, es: 92, fr: 91, de: 91, ja: 87, ko: 86, vi: 82,
      pl: 88, it: 90, ru: 89, uk: 86, pt: 90, cs: 84, tr: 85, ar: 84, he: 79,
      sv: 88, bg: 82, nl: 89, ne: 66, hi: 70, da: 86, ca: 85, id: 84, th: 78, hu: 81, hy: 68,
    },
    supportedLanguages: WHISPER_ALL_29,
    speed: 2,
    sizeLabel: '845 MB',
    sizeMb: 845,
    engine: 'whisper-ggml',
    defaultParams: { computeDevice: 'auto', beamSize: 2, temperature: 0.0 },
  },
  {
    id: 'whisper-large-v3',
    name: 'Whisper Large v3',
    description: 'Full-depth Whisper checkpoint with built-in speech-to-English translation across 90+ locales.',
    livePreview: false,
    translates: true,
    scores: {
      en: 94, zh: 88, 'zh-TW': 87, es: 95, fr: 94, de: 94, ja: 90, ko: 89, vi: 85,
      pl: 90, it: 93, ru: 91, uk: 88, pt: 93, cs: 86, tr: 88, ar: 86, he: 82,
      sv: 91, bg: 85, nl: 91, ne: 69, hi: 71, da: 88, ca: 88, id: 86, th: 80, hu: 84, hy: 72,
    },
    supportedLanguages: WHISPER_ALL_29,
    speed: 1,
    sizeLabel: '1.1 GB',
    sizeMb: 1107,
    engine: 'whisper-ggml',
    defaultParams: { computeDevice: 'gpu', beamSize: 5, temperature: 0.0 },
  },
  {
    id: 'voxtral-mini-4b-realtime',
    name: 'Voxtral Mini 4B Realtime',
    description: 'Streaming multimodal voice model excelling in rapid Romance-language and English dictation.',
    livePreview: true,
    translates: false,
    scores: {
      en: 89, hi: 74, es: 95, fr: 93, de: 88, it: 95, pt: 91, nl: 85, ar: 82,
    },
    supportedLanguages: ['en', 'hi', 'es', 'fr', 'de', 'it', 'pt', 'nl', 'ar'],
    speed: 1,
    sizeLabel: '2.7 GB',
    sizeMb: 2699,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'gpu', quantization: 'Q4_K_M', chunkLatencyMs: 280, smartPunctuation: true },
  },
  {
    id: 'voxtral-mini-3b',
    name: 'Voxtral Mini 3B',
    description: 'Mistral-powered multimodal audio model combining clean dictation with cross-language translation.',
    livePreview: false,
    translates: true,
    scores: {
      en: 95, hi: 80, es: 94, fr: 96, de: 91, it: 93, pt: 91, nl: 88, ar: 83,
    },
    supportedLanguages: ['en', 'hi', 'es', 'fr', 'de', 'it', 'pt', 'nl', 'ar'],
    speed: 1,
    sizeLabel: '2.8 GB',
    sizeMb: 2847,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'gpu', quantization: 'Q4_K_M', smartPunctuation: true },
  },
  {
    id: 'whisper-medium',
    name: 'Whisper Medium',
    description: 'Classic mid-sized Whisper model with broad 29-language coverage and moderate memory usage.',
    livePreview: false,
    translates: true,
    scores: {
      en: 90, zh: 81, 'zh-TW': 80, es: 88, fr: 87, de: 87, ja: 82, ko: 80, vi: 76,
      pl: 83, it: 86, ru: 84, uk: 80, pt: 86, cs: 78, tr: 80, ar: 78, he: 73,
      sv: 83, bg: 76, nl: 85, ne: 58, hi: 64, da: 80, ca: 80, id: 78, th: 70, hu: 75, hy: 60,
    },
    supportedLanguages: WHISPER_ALL_29,
    speed: 2,
    sizeLabel: '793 MB',
    sizeMb: 793,
    engine: 'whisper-ggml',
    defaultParams: { computeDevice: 'auto', beamSize: 3, temperature: 0.0 },
  },
  {
    id: 'whisper-small',
    name: 'Whisper Small',
    description: 'Lightweight multilingual Whisper footprint suited for laptops without discrete graphics.',
    livePreview: false,
    translates: true,
    scores: {
      en: 84, zh: 75, 'zh-TW': 74, es: 83, fr: 82, de: 82, ja: 76, ko: 74, vi: 69,
      pl: 77, it: 81, ru: 79, uk: 73, pt: 81, cs: 71, tr: 73, ar: 70, he: 65,
      sv: 77, bg: 69, nl: 79, hi: 56, da: 74, ca: 74, id: 72, hu: 68,
    },
    supportedLanguages: [
      'en', 'zh', 'zh-TW', 'es', 'fr', 'de', 'ja', 'ko', 'vi', 'pl', 'it', 'ru', 'uk',
      'pt', 'cs', 'tr', 'ar', 'he', 'sv', 'bg', 'nl', 'hi', 'da', 'ca', 'id', 'hu',
    ],
    speed: 3,
    sizeLabel: '257 MB',
    sizeMb: 257,
    engine: 'whisper-ggml',
    defaultParams: { computeDevice: 'auto', beamSize: 2, temperature: 0.0 },
  },
  {
    id: 'parakeet-ultra',
    name: 'Parakeet Ultra',
    description: 'High-precision TDT model spanning European languages with balanced desktop speed.',
    livePreview: false,
    translates: false,
    scores: {
      en: 93, es: 95, fr: 95, de: 94, it: 94, pt: 93, pl: 91, nl: 92, sv: 90, da: 89,
      cs: 89, bg: 87, uk: 88, ru: 90, ca: 90, hu: 88,
    },
    supportedLanguages: EUROPEAN_25,
    speed: 3,
    sizeLabel: '706 MB',
    sizeMb: 706,
    engine: 'onnx-tdt',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'beam', itn: true, cpuThreads: 4 },
  },
  {
    id: 'parakeet-tdt-0.6b-v3',
    name: 'Parakeet TDT 0.6B v3',
    description: 'Versatile third-generation TDT model combining fast decoding with strong European accuracy.',
    livePreview: false,
    translates: false,
    scores: {
      en: 92, es: 92, fr: 91, de: 91, it: 91, pt: 90, pl: 89, nl: 89, sv: 87, da: 86,
      cs: 86, bg: 84, uk: 85, ru: 87, ca: 87, hu: 85,
    },
    supportedLanguages: EUROPEAN_25,
    speed: 3,
    sizeLabel: '705 MB',
    sizeMb: 705,
    engine: 'onnx-tdt',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'greedy', itn: true, cpuThreads: 4 },
  },
  {
    id: 'parakeet-tdt-0.6b-v2',
    name: 'Parakeet TDT 0.6B v2',
    description: 'Streamlined English-only TDT model that stays snappy even on older CPUs.',
    livePreview: false,
    translates: false,
    scores: { en: 92 },
    supportedLanguages: ['en'],
    speed: 4,
    sizeLabel: '696 MB',
    sizeMb: 696,
    engine: 'onnx-tdt',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'greedy', itn: true, cpuThreads: 4 },
  },
  {
    id: 'parakeet-tdt-ctc-110m',
    name: 'Parakeet TDT-CTC 110M',
    description: 'Ultra-tiny English model that transcribes nearly instantaneously on any CPU.',
    livePreview: false,
    translates: false,
    scores: { en: 86 },
    supportedLanguages: ['en'],
    speed: 4,
    sizeLabel: '129 MB',
    sizeMb: 129,
    engine: 'onnx-ctc',
    defaultParams: { computeDevice: 'cpu', decodingStrategy: 'greedy', itn: true, cpuThreads: 4 },
  },
  {
    id: 'canary-180m-flash',
    name: 'Canary 180M Flash',
    description: 'Featherweight encoder-decoder for rapid European dictation and quick English translation.',
    livePreview: false,
    translates: true,
    scores: { en: 87, es: 86, fr: 86, de: 85, it: 84, pt: 84 },
    supportedLanguages: ['en', 'es', 'fr', 'de', 'it', 'pt'],
    speed: 4,
    sizeLabel: '208 MB',
    sizeMb: 208,
    engine: 'onnx-ctc',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'greedy', itn: true, cpuThreads: 4 },
  },
  {
    id: 'canary-1b-v2',
    name: 'Canary 1B v2',
    description: 'Precision European speech recognizer with native translation and clean punctuation.',
    livePreview: false,
    translates: true,
    scores: {
      en: 93, es: 95, fr: 95, de: 94, it: 93, pt: 93, pl: 90, nl: 91, sv: 89, da: 88,
      cs: 88, bg: 85, uk: 86, ru: 88, ca: 89, hu: 86,
    },
    supportedLanguages: EUROPEAN_25,
    speed: 2,
    sizeLabel: '1.1 GB',
    sizeMb: 1091,
    engine: 'onnx-ctc',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'beam', itn: true, cpuThreads: 4 },
  },
  {
    id: 'cohere-transcribe',
    name: 'Cohere Transcribe',
    description: 'Enterprise-grade multilingual model strong across European languages including Polish.',
    livePreview: false,
    translates: false,
    scores: {
      en: 89, es: 91, fr: 91, de: 90, it: 90, pt: 89, pl: 93, nl: 88, ar: 84,
    },
    supportedLanguages: ['en', 'es', 'fr', 'de', 'it', 'pt', 'pl', 'nl', 'ar'],
    speed: 2,
    sizeLabel: '1.5 GB',
    sizeMb: 1486,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'gpu', quantization: 'Q4_K_M', smartPunctuation: true },
  },
  {
    id: 'cohere-transcribe-arabic-07-2026',
    name: 'Cohere Transcribe Arabic',
    description: 'Dedicated Arabic and bilingual English audio-LLM tuned for Modern Standard Arabic, regional dialects, and code-switching.',
    livePreview: false,
    translates: false,
    scores: { ar: 96, en: 88 },
    supportedLanguages: ['ar', 'en'],
    speed: 2,
    sizeLabel: '1.56 GB',
    sizeMb: 1558,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'gpu', quantization: 'Q4_K_M', smartPunctuation: true },
  },
  {
    id: 'granite-speech-5.0-470m',
    name: 'Granite Speech 5.0 470M TurboCTC',
    description: 'Compact IBM TurboCTC engine for rapid English technical and developer dictation.',
    livePreview: false,
    translates: false,
    scores: { en: 92 },
    supportedLanguages: ['en'],
    speed: 4,
    sizeLabel: '482 MB',
    sizeMb: 482,
    engine: 'onnx-ctc',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'greedy', itn: true, cpuThreads: 4 },
  },
  {
    id: 'granite-speech-4.1-2b',
    name: 'Granite Speech 4.1 2B',
    description: 'Accurate enterprise speech-to-text with multilingual translation support on GPU.',
    livePreview: false,
    translates: true,
    scores: { en: 93, es: 88, fr: 88, de: 87, it: 86, pt: 86 },
    supportedLanguages: ['en', 'es', 'fr', 'de', 'it', 'pt'],
    speed: 2,
    sizeLabel: '1.5 GB',
    sizeMb: 1529,
    engine: 'audio-llm',
    defaultParams: { computeDevice: 'gpu', quantization: 'Q4_K_M', smartPunctuation: true },
  },
  {
    id: 'gigaam-v4-e2e-rnnt',
    name: 'GigaAM v4 E2E-RNN-T',
    description: 'Dedicated high-speed Russian RNN-T model with crisp punctuation and MIT license.',
    livePreview: false,
    translates: false,
    scores: { ru: 96 },
    supportedLanguages: ['ru'],
    speed: 4,
    sizeLabel: '243 MB',
    sizeMb: 243,
    engine: 'onnx-tdt',
    defaultParams: { computeDevice: 'auto', decodingStrategy: 'greedy', itn: true, cpuThreads: 4 },
  },
];

export const REGISTRY_BY_ID = new Map(
  modelsRegistry.models.map((entry) => [entry.id, entry])
);

export const MODELS_CATALOG: ModelSpec[] = RAW_MODELS_CATALOG.map((model) => {
  const reg = REGISTRY_BY_ID.get(model.id);
  return {
    ...model,
    repo: reg?.repo,
    nativeEngineReady: reg?.runtimeReady ?? true,
    downloadFileName: reg?.files[0]?.name ?? model.downloadFileName,
    license: reg?.license,
    sha256: reg?.files[0]?.sha256,
  };
});

export const UNLISTED_OTHER_MODELS_COUNT = 36;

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

export function getCompositeScore(model: ModelSpec, langs: LanguageCode[]): number | null {
  const values = langs
    .map((code) => model.scores[code])
    .filter((v): v is number => typeof v === 'number');
  if (values.length === 0) return null;
  const avg = values.reduce((sum, val) => sum + val, 0) / values.length;
  return Math.round(avg);
}

export function getCoverageCount(model: ModelSpec, langs: LanguageCode[]): number {
  return langs.filter((code) => model.supportedLanguages.includes(code)).length;
}
