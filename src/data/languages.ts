export interface LanguageMeta {
  name: string;
  nativeName: string;
  priority: number;
  direction?: 'rtl';
}

export const LANGUAGES = {
  en: { name: 'English', nativeName: 'English', priority: 1 },
  zh: { name: 'Simplified Chinese', nativeName: '简体中文', priority: 2 },
  'zh-TW': { name: 'Traditional Chinese', nativeName: '繁體中文', priority: 3 },
  es: { name: 'Spanish', nativeName: 'Español', priority: 4 },
  fr: { name: 'French', nativeName: 'Français', priority: 5 },
  de: { name: 'German', nativeName: 'Deutsch', priority: 6 },
  ja: { name: 'Japanese', nativeName: '日本語', priority: 7 },
  ko: { name: 'Korean', nativeName: '한국어', priority: 8 },
  vi: { name: 'Vietnamese', nativeName: 'Tiếng Việt', priority: 9 },
  pl: { name: 'Polish', nativeName: 'Polski', priority: 10 },
  it: { name: 'Italian', nativeName: 'Italiano', priority: 11 },
  ru: { name: 'Russian', nativeName: 'Русский', priority: 12 },
  uk: { name: 'Ukrainian', nativeName: 'Українська', priority: 13 },
  pt: { name: 'Portuguese', nativeName: 'Português', priority: 14 },
  cs: { name: 'Czech', nativeName: 'Čeština', priority: 15 },
  tr: { name: 'Turkish', nativeName: 'Türkçe', priority: 16 },
  ar: { name: 'Arabic', nativeName: 'العربية', priority: 17, direction: 'rtl' },
  he: { name: 'Hebrew', nativeName: 'עברית', priority: 18, direction: 'rtl' },
  sv: { name: 'Swedish', nativeName: 'Svenska', priority: 19 },
  bg: { name: 'Bulgarian', nativeName: 'Български', priority: 20 },
  nl: { name: 'Dutch', nativeName: 'Nederlands', priority: 21 },
  ne: { name: 'Nepali', nativeName: 'नेपाली', priority: 22 },
  hi: { name: 'Hindi', nativeName: 'हिन्दी', priority: 23 },
  da: { name: 'Danish', nativeName: 'Dansk', priority: 24 },
  ca: { name: 'Catalan', nativeName: 'Català', priority: 25 },
  id: { name: 'Indonesian', nativeName: 'Bahasa Indonesia', priority: 26 },
  th: { name: 'Thai', nativeName: 'ไทย', priority: 27 },
  hu: { name: 'Hungarian', nativeName: 'Magyar', priority: 28 },
  hy: { name: 'Armenian', nativeName: 'Հայերեն', priority: 29 },
} as const satisfies Record<string, LanguageMeta>;

export type LanguageCode = keyof typeof LANGUAGES;

export const SORTED_LANGUAGES: { code: LanguageCode; meta: LanguageMeta }[] = (
  Object.keys(LANGUAGES) as LanguageCode[]
)
  .map((code) => ({ code, meta: LANGUAGES[code] as LanguageMeta }))
  .sort((a, b) => a.meta.priority - b.meta.priority);

const CODE_LOOKUP: Record<string, LanguageCode> = Object.fromEntries(
  (Object.keys(LANGUAGES) as LanguageCode[]).map((code) => [code.toLowerCase(), code])
);

export function normalizeLanguageCode(raw: string): LanguageCode | null {
  if (!raw) return null;
  if (raw in LANGUAGES) return raw as LanguageCode;
  return CODE_LOOKUP[raw.trim().toLowerCase()] ?? null;
}

const BCP47_MAP: Record<LanguageCode, string> = {
  en: 'en-US',
  zh: 'zh-CN',
  'zh-TW': 'zh-TW',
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
  sv: 'sv-SE',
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
};

export function toBcp47(code: LanguageCode): string {
  return BCP47_MAP[code] ?? 'en-US';
}
