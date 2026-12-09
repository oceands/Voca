import React, { useMemo, useState } from 'react';
import { Check, Search, ShieldCheck, X } from 'lucide-react';
import { AcousticBlossomLogo } from '../../components/AcousticBlossomLogo';
import { LANGUAGES, SORTED_LANGUAGES } from '../../data/languages';
import { useSettingsStore } from '../../stores/settingsStore';

export const WelcomeLanguagesStep: React.FC = () => {
  const selectedLanguages = useSettingsStore((s) => s.settings.selectedLanguages);
  const toggleSelectedLanguage = useSettingsStore((s) => s.toggleSelectedLanguage);
  const [query, setQuery] = useState('');

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return SORTED_LANGUAGES;
    return SORTED_LANGUAGES.filter(
      ({ code, meta }) =>
        code.toLowerCase().includes(q) ||
        meta.name.toLowerCase().includes(q) ||
        meta.nativeName.toLowerCase().includes(q)
    );
  }, [query]);

  return (
    <div className="flex flex-col items-center text-center gap-6">
      <div className="flex flex-col items-center gap-4">
        <AcousticBlossomLogo size={54} animated />

        <div
          className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-medium"
          style={{
            backgroundColor: 'var(--voca-surface)',
            color: 'var(--voca-text-muted)',
            border: '1px solid var(--voca-border)',
          }}
        >
          <ShieldCheck size={13} style={{ color: 'var(--voca-teal-text)' }} />
          <span>100% local · Nothing leaves this computer</span>
        </div>

        <h1
          className="font-display text-[44px] sm:text-[50px] leading-[1.04] tracking-[-0.025em]"
          style={{ color: 'var(--voca-text)' }}
        >
          Your voice, typed{' '}
          <em className="italic" style={{ color: 'var(--voca-teal-text)' }}>
            anywhere
          </em>
          .
        </h1>

        <p
          className="text-[15px] max-w-lg leading-relaxed"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          Pick the languages you speak. Voca uses your selection to score and recommend the best
          on-device speech models.
        </p>
      </div>

      <div
        className="w-full rounded-2xl overflow-hidden text-left"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
          boxShadow: 'var(--voca-shadow-sm)',
        }}
      >
        {/* Selected pills + Search */}
        <div
          className="px-4 py-3 flex flex-wrap items-center gap-2"
          style={{ borderBottom: '1px solid var(--voca-border)' }}
        >
          {selectedLanguages.map((code) => {
            const meta = LANGUAGES[code];
            const canRemove = selectedLanguages.length > 1;
            return (
              <span
                key={code}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium"
                style={{
                  backgroundColor: 'var(--voca-teal-soft)',
                  color: 'var(--voca-teal-text)',
                  border: '1px solid var(--voca-teal)',
                }}
              >
                <span>{meta?.nativeName ?? code}</span>
                {canRemove && (
                  <button
                    type="button"
                    onClick={() => toggleSelectedLanguage(code)}
                    aria-label={`Remove ${meta?.name ?? code}`}
                    className="cursor-pointer opacity-80 hover:opacity-100"
                  >
                    <X size={12} />
                  </button>
                )}
              </span>
            );
          })}

          <div className="flex items-center gap-2 flex-1 min-w-[160px] pl-1">
            <Search size={14} style={{ color: 'var(--voca-text-subtle)' }} />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search languages (e.g. English, العربية, हिन्दी)..."
              className="w-full bg-transparent outline-none text-xs py-1"
              style={{ color: 'var(--voca-text)' }}
            />
          </div>
        </div>

        {/* Language Grid */}
        <div className="p-3.5 max-h-[252px] overflow-y-auto grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2">
          {filtered.map(({ code, meta }) => {
            const active = selectedLanguages.includes(code);
            return (
              <button
                key={code}
                type="button"
                onClick={() => toggleSelectedLanguage(code)}
                className="px-3 py-2.5 rounded-xl text-left flex items-center justify-between gap-2 cursor-pointer transition-colors"
                style={{
                  backgroundColor: active
                    ? 'var(--voca-teal-soft)'
                    : 'var(--voca-surface-subtle)',
                  border: active
                    ? '1px solid var(--voca-teal)'
                    : '1px solid var(--voca-border)',
                }}
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-1.5">
                    <span
                      className="text-sm font-medium truncate"
                      dir={meta.direction}
                      style={{ color: 'var(--voca-text)' }}
                    >
                      {meta.nativeName}
                    </span>
                    {meta.direction === 'rtl' && (
                      <span
                        className="font-mono-code text-[10px] px-1.5 py-0.5 rounded"
                        style={{
                          backgroundColor: 'var(--voca-surface)',
                          color: 'var(--voca-text-subtle)',
                        }}
                      >
                        RTL
                      </span>
                    )}
                  </div>
                  <div
                    className="text-xs truncate"
                    style={{
                      color: active ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
                    }}
                  >
                    {meta.name}
                  </div>
                </div>

                <span
                  className="w-4 h-4 rounded-full flex items-center justify-center shrink-0"
                  style={{
                    backgroundColor: active ? 'var(--voca-teal)' : 'transparent',
                    color: '#0B0C0F',
                    border: active ? 'none' : '1px solid var(--voca-border-strong)',
                  }}
                >
                  {active && <Check size={11} strokeWidth={2.5} />}
                </span>
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
};
