import catalogJson from '../../src-tauri/src/catalog/catalog.json';

export type LanguageCode = string;

export interface LanguageMeta {
  code: LanguageCode;
  name: string;
  nativeName: string;
  priority: number;
  modelCount: number;
  direction?: 'rtl';
}

const RTL_CODES = new Set(['ar', 'he', 'fa', 'ur', 'ps', 'sd', 'yi']);

const DISPLAY_OVERRIDES: Record<string, { name: string; nativeName: string }> = {
  zh: { name: 'Simplified Chinese', nativeName: '简体中文' },
  'zh-TW': { name: 'Traditional Chinese', nativeName: '繁體中文' },
  fil: { name: 'Filipino', nativeName: 'Filipino' },
  yue: { name: 'Cantonese', nativeName: '粵語' },
  nb: { name: 'Norwegian', nativeName: 'Norsk' },
};

const TOP_GLOBAL_ORDER = [
  'en',
  'zh',
  'es',
  'ar',
  'hi',
  'fr',
  'de',
  'ja',
  'ko',
  'pt',
  'ru',
  'it',
  'tr',
  'vi',
  'nl',
  'pl',
  'uk',
  'id',
  'th',
  'zh-TW',
];

const LANGUAGE_ALIASES: Record<string, string[]> = {
  fa: ['farsi', 'persian', 'فارسی'],
  yue: ['cantonese', 'yue', '粤语', '粵語'],
  fil: ['tagalog', 'pilipino', 'filipino'],
  zh: ['mandarin', 'chinese', 'putonghua', '中文', '普通话'],
  'zh-TW': ['traditional chinese', 'taiwanese', '繁體中文', '國語'],
  nb: ['norwegian', 'bokmal', 'bokmål', 'norsk'],
  ms: ['malaysian', 'malay', 'melayu', 'bahasa melayu'],
  he: ['ivrit', 'hebrew', 'עברית'],
  hi: ['hindustani', 'hindi', 'हिन्दी'],
  ja: ['nihongo', 'japanese', '日本語'],
  ur: ['urdu', 'اردو'],
  bn: ['bengali', 'bangla', 'বাংলা'],
  pa: ['punjabi', 'panjabi', 'ਪੰਜਾਬੀ'],
  el: ['greek', 'ellinika', 'ελληνικά'],
  sw: ['swahili', 'kiswahili'],
  km: ['khmer', 'cambodian'],
  my: ['burmese', 'myanmar'],
  si: ['sinhala', 'sinhalese'],
  nl: ['dutch', 'flemish', 'nederlands'],
  ca: ['catalan', 'valencian'],
};

const englishDisplayNames =
  typeof Intl !== 'undefined' && typeof Intl.DisplayNames === 'function'
    ? new Intl.DisplayNames(['en'], { type: 'language' })
    : null;

function capitalizeFirst(value: string): string {
  if (!value) return value;
  return value.charAt(0).toLocaleUpperCase() + value.slice(1);
}

/**
 * Canonicalize any spoken language tag into Voca's unified language code.
 * Preserves `zh-TW` separately from `zh`, strips regional suffixes otherwise,
 * and maps legacy ISO aliases (`no -> nb`, `tl -> fil`, `jw -> jv`, `iw -> he`).
 */
export function canonicalLanguageCode(raw: string): LanguageCode {
  const trimmed = raw.trim();
  if (!trimmed) return '';
  const lower = trimmed.toLowerCase().replace(/_/g, '-');
  if (
    lower === 'zh-tw' ||
    lower === 'zh-hant' ||
    lower.startsWith('zh-tw-') ||
    lower.startsWith('zh-hant-')
  ) {
    return 'zh-TW';
  }
  const base = lower.split('-')[0] || lower;
  switch (base) {
    case 'no':
      return 'nb';
    case 'tl':
      return 'fil';
    case 'jw':
      return 'jv';
    case 'iw':
      return 'he';
    default:
      return base;
  }
}

function resolveDisplayNames(code: string): { name: string; nativeName: string } {
  const override = DISPLAY_OVERRIDES[code];
  if (override) return override;

  const displayTag = code === 'nb' ? 'no' : code;
  let englishName = code.toUpperCase();
  if (englishDisplayNames) {
    try {
      const resolved = englishDisplayNames.of(displayTag);
      if (resolved && resolved.toLowerCase() !== displayTag.toLowerCase()) {
        englishName = capitalizeFirst(resolved);
      }
    } catch {
      // Fallback to code label when Intl rejects a tag
    }
  }

  let nativeName = englishName;
  if (typeof Intl !== 'undefined' && typeof Intl.DisplayNames === 'function') {
    try {
      const nativeFormatter = new Intl.DisplayNames([displayTag, 'en'], { type: 'language' });
      const resolvedNative = nativeFormatter.of(displayTag);
      if (resolvedNative && resolvedNative.toLowerCase() !== displayTag.toLowerCase()) {
        nativeName = capitalizeFirst(resolvedNative);
      }
    } catch {
      nativeName = englishName;
    }
  }

  return { name: englishName, nativeName };
}

function buildLanguageMeta(code: string, modelCount: number, priority: number): LanguageMeta {
  const { name, nativeName } = resolveDisplayNames(code);
  const meta: LanguageMeta = {
    code,
    name,
    nativeName,
    priority,
    modelCount,
  };
  if (RTL_CODES.has(code)) {
    meta.direction = 'rtl';
  }
  return meta;
}

const modelCountByCode = new Map<string, number>();
for (const model of catalogJson.models) {
  const seenInModel = new Set<string>();
  for (const rawLang of model.supportedLanguages) {
    const code = canonicalLanguageCode(rawLang);
    if (!code || seenInModel.has(code)) continue;
    seenInModel.add(code);
    modelCountByCode.set(code, (modelCountByCode.get(code) ?? 0) + 1);
  }
}

const topGlobalRank = new Map<string, number>(
  TOP_GLOBAL_ORDER.map((code, idx) => [code, idx])
);

const sortedEntries: { code: LanguageCode; meta: LanguageMeta }[] = Array.from(
  modelCountByCode.entries()
)
  .map(([code, count]) => ({
    code,
    meta: buildLanguageMeta(code, count, 0),
  }))
  .sort((a, b) => {
    if (b.meta.modelCount !== a.meta.modelCount) {
      return b.meta.modelCount - a.meta.modelCount;
    }
    const rankA = topGlobalRank.get(a.code) ?? Number.MAX_SAFE_INTEGER;
    const rankB = topGlobalRank.get(b.code) ?? Number.MAX_SAFE_INTEGER;
    if (rankA !== rankB) {
      return rankA - rankB;
    }
    return a.meta.name.localeCompare(b.meta.name, 'en');
  })
  .map((entry, idx) => ({
    code: entry.code,
    meta: { ...entry.meta, priority: idx + 1 },
  }));

export const ALL_SPOKEN_LANGUAGES: { code: LanguageCode; meta: LanguageMeta }[] = sortedEntries;

export const SORTED_LANGUAGES: { code: LanguageCode; meta: LanguageMeta }[] = ALL_SPOKEN_LANGUAGES;

export const LANGUAGES: Record<string, LanguageMeta> = Object.fromEntries(
  ALL_SPOKEN_LANGUAGES.map(({ code, meta }) => [code, meta])
);

export function getLanguageMeta(raw: string): LanguageMeta {
  const canon = canonicalLanguageCode(raw) || raw.trim();
  return LANGUAGES[canon] ?? buildLanguageMeta(canon || 'en', 0, 999);
}

export function normalizeLanguageCode(raw: string): LanguageCode | null {
  if (!raw) return null;
  const canon = canonicalLanguageCode(raw);
  if (!canon) return null;
  return canon in LANGUAGES ? canon : null;
}

export function searchLanguages(
  query: string,
  pool: { code: LanguageCode; meta: LanguageMeta }[] = ALL_SPOKEN_LANGUAGES
): { code: LanguageCode; meta: LanguageMeta }[] {
  const q = query.trim().toLowerCase();
  if (!q) return pool;

  const ranked: {
    entry: { code: LanguageCode; meta: LanguageMeta };
    tier: number;
    idx: number;
  }[] = [];

  for (let idx = 0; idx < pool.length; idx++) {
    const entry = pool[idx];
    const codeLower = entry.code.toLowerCase();
    const nameLower = entry.meta.name.toLowerCase();
    const nativeLower = entry.meta.nativeName.toLowerCase();
    const aliases = LANGUAGE_ALIASES[entry.code] ?? [];

    let tier: number | null = null;
    if (codeLower === q || aliases.some((a) => a.toLowerCase() === q)) {
      tier = 0;
    } else if (
      codeLower.startsWith(q) ||
      nameLower.startsWith(q) ||
      nativeLower.startsWith(q) ||
      aliases.some((a) => a.toLowerCase().startsWith(q))
    ) {
      tier = 1;
    } else if (
      codeLower.includes(q) ||
      nameLower.includes(q) ||
      nativeLower.includes(q) ||
      aliases.some((a) => a.toLowerCase().includes(q))
    ) {
      tier = 2;
    }

    if (tier !== null) {
      ranked.push({ entry, tier, idx });
    }
  }

  ranked.sort((a, b) => a.tier - b.tier || a.idx - b.idx);
  return ranked.map((r) => r.entry);
}

const BCP47_MAP: Record<string, string> = {
  en: 'en-US',
  zh: 'zh-CN',
  'zh-TW': 'zh-TW',
  yue: 'yue-HK',
  es: 'es-ES',
  fr: 'fr-FR',
  de: 'de-DE',
  ja: 'ja-JP',
  ko: 'ko-KR',
  vi: 'vi-VN',
  pl: 'pl-PL',
  it: 'it-IT',
  ru: 'ru-RU',
  uk: 'uk-UA',
  pt: 'pt-PT',
  cs: 'cs-CZ',
  tr: 'tr-TR',
  ar: 'ar-SA',
  he: 'he-IL',
  fa: 'fa-IR',
  ur: 'ur-PK',
  sv: 'sv-SE',
  nb: 'nb-NO',
  fil: 'fil-PH',
  bg: 'bg-BG',
  nl: 'nl-NL',
  ne: 'ne-NP',
  hi: 'hi-IN',
  da: 'da-DK',
  ca: 'ca-ES',
  id: 'id-ID',
  th: 'th-TH',
  hu: 'hu-HU',
  hy: 'hy-AM',
  el: 'el-GR',
  bn: 'bn-BD',
  ta: 'ta-IN',
  sw: 'sw-KE',
  ms: 'ms-MY',
};

export function toBcp47(code: LanguageCode): string {
  const canon = canonicalLanguageCode(code);
  return BCP47_MAP[canon] ?? (canon || 'en-US');
}
