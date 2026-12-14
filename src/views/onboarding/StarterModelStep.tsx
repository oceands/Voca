import React, { useMemo, useState } from 'react';
import { Check, ChevronDown, ChevronUp, Radio } from 'lucide-react';
import {
  computeDynamicBadges,
  getCompositeScore,
  getCoverageCount,
  getScoreTier,
} from '../../data/modelsCatalog';
import { useModelStore } from '../../stores/modelStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { LanguageCode, ModelSpec } from '../../types/voca';

interface StarterModelStepProps {
  selectedStarterId: string;
  onSelectStarter: (modelId: string) => void;
}

interface CuratedChoice {
  label: string;
  hint: string;
  model: ModelSpec;
}

const SpeedBars: React.FC<{ speed: 1 | 2 | 3 | 4 }> = ({ speed }) => (
  <div className="flex items-end gap-0.5 h-3" aria-label={`Speed ${speed} of 4`}>
    {[1, 2, 3, 4].map((bar) => (
      <span
        key={bar}
        className="w-1 rounded-xs"
        style={{
          height: `${4 + bar * 2}px`,
          backgroundColor:
            bar <= speed ? 'var(--voca-text-muted)' : 'var(--voca-border-strong)',
        }}
      />
    ))}
  </div>
);

export function pickCuratedStarterModels(
  catalog: ModelSpec[],
  selectedLanguages: LanguageCode[],
  computeTier: 'gpu' | 'cpu'
): CuratedChoice[] {
  if (catalog.length === 0) return [];
  const badges = computeDynamicBadges(catalog, selectedLanguages, computeTier);

  const covering = catalog.filter((m) =>
    selectedLanguages.every((lang) => m.supportedLanguages.includes(lang))
  );
  const pool = covering.length >= 3 ? covering : catalog;

  const findByBadge = (target: string): ModelSpec | undefined =>
    catalog.find((m) => badges[m.id]?.includes(target as never));

  const recommended =
    findByBadge('Best for Arabic') ??
    findByBadge('Recommended') ??
    pool[0];

  const faster =
    pool
      .filter((m) => m.id !== recommended.id && badges[m.id]?.includes('Fastest'))
      .at(0) ??
    [...pool]
      .filter((m) => m.id !== recommended.id)
      .sort((a, b) => b.speed - a.speed || a.sizeMb - b.sizeMb)[0] ??
    recommended;

  const accurate =
    pool
      .filter(
        (m) =>
          m.id !== recommended.id &&
          m.id !== faster.id &&
          badges[m.id]?.includes('Best Accuracy')
      )
      .at(0) ??
    [...pool]
      .filter((m) => m.id !== recommended.id && m.id !== faster.id)
      .sort(
        (a, b) =>
          (getCompositeScore(b, selectedLanguages) ?? b.benchmarks.accuracy) -
          (getCompositeScore(a, selectedLanguages) ?? a.benchmarks.accuracy)
      )[0] ??
    recommended;

  const out: CuratedChoice[] = [
    {
      label: selectedLanguages.includes('ar') && badges[recommended.id]?.includes('Best for Arabic')
        ? 'Best for Arabic'
        : 'Recommended',
      hint: 'Best balance of accuracy and speed for your setup',
      model: recommended,
    },
  ];
  if (faster.id !== recommended.id) {
    out.push({
      label: 'Faster',
      hint: faster.livePreview
        ? 'Lightweight with live word preview as you speak'
        : 'Lighter download and quick response time',
      model: faster,
    });
  }
  if (accurate.id !== recommended.id && accurate.id !== faster.id) {
    out.push({
      label: 'More accurate',
      hint: 'Highest transcription precision across your languages',
      model: accurate,
    });
  }
  return out;
}

export const StarterModelStep: React.FC<StarterModelStepProps> = ({
  selectedStarterId,
  onSelectStarter,
}) => {
  const selectedLanguages = useSettingsStore((s) => s.settings.selectedLanguages);
  const catalog = useModelStore((s) => s.catalog);
  const computeTier = useModelStore((s) => s.computeTier);
  const installedModelIds = useModelStore((s) => s.installedModelIds);
  const downloadingModels = useModelStore((s) => s.downloadingModels);

  const [showAll, setShowAll] = useState(false);

  const curated = useMemo(
    () => pickCuratedStarterModels(catalog, selectedLanguages, computeTier),
    [catalog, computeTier, selectedLanguages]
  );

  const sortedAll = useMemo(() => {
    return [...catalog].sort(
      (a, b) =>
        getCoverageCount(b, selectedLanguages) - getCoverageCount(a, selectedLanguages) ||
        (getCompositeScore(b, selectedLanguages) ?? 0) -
          (getCompositeScore(a, selectedLanguages) ?? 0)
    );
  }, [catalog, selectedLanguages]);

  return (
    <div className="flex flex-col items-center text-center gap-6">
      <div className="flex flex-col items-center gap-3">
        <h1
          className="font-display text-[42px] sm:text-[46px] leading-[1.06] tracking-[-0.025em]"
          style={{ color: 'var(--voca-text)' }}
        >
          Choose your{' '}
          <em className="italic" style={{ color: 'var(--voca-teal-text)' }}>
            starter
          </em>{' '}
          model.
        </h1>
        <p
          className="text-[15px] max-w-lg leading-relaxed"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          It downloads quietly in the background while you finish the next steps—always saved on
          this computer.
        </p>
      </div>

      {/* 3 Curated Cards */}
      <div className="w-full flex flex-col gap-3 text-left">
        {curated.map(({ label, hint, model }) => {
          const isSelected = selectedStarterId === model.id;
          const isInstalled = installedModelIds.includes(model.id);
          const progress = downloadingModels[model.id];
          const composite = getCompositeScore(model, selectedLanguages);
          const tier = composite !== null ? getScoreTier(composite) : null;

          return (
            <button
              key={model.id}
              type="button"
              onClick={() => onSelectStarter(model.id)}
              className="w-full px-5 py-4 rounded-2xl flex items-center justify-between gap-4 cursor-pointer transition-colors text-left"
              style={{
                backgroundColor: isSelected ? 'var(--voca-teal-soft)' : 'var(--voca-surface)',
                border: isSelected
                  ? '1px solid var(--voca-teal)'
                  : '1px solid var(--voca-border)',
                boxShadow: 'var(--voca-shadow-sm)',
              }}
            >
              <div className="flex items-start gap-3.5 min-w-0">
                <span
                  className="mt-0.5 w-5 h-5 rounded-full flex items-center justify-center shrink-0"
                  style={{
                    backgroundColor: isSelected ? 'var(--voca-teal)' : 'transparent',
                    color: '#0B0C0F',
                    border: isSelected ? 'none' : '1px solid var(--voca-border-strong)',
                  }}
                >
                  {isSelected && <Check size={12} strokeWidth={2.5} />}
                </span>

                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span
                      className="text-xs font-mono-code uppercase tracking-wider font-semibold"
                      style={{
                        color: isSelected ? 'var(--voca-teal-text)' : 'var(--voca-text-subtle)',
                      }}
                    >
                      {label}
                    </span>
                    <span className="text-sm font-semibold" style={{ color: 'var(--voca-text)' }}>
                      {model.name}
                    </span>
                    {model.livePreview && (
                      <span
                        className="inline-flex items-center gap-1 text-[11px] px-2 py-0.5 rounded-full"
                        style={{
                          backgroundColor: 'var(--voca-surface-subtle)',
                          color: 'var(--voca-teal-text)',
                        }}
                      >
                        <Radio size={11} />
                        <span>Live preview</span>
                      </span>
                    )}
                    {isInstalled && (
                      <span
                        className="text-[11px] px-2 py-0.5 rounded-full font-medium"
                        style={{
                          backgroundColor: 'rgba(52, 211, 153, 0.16)',
                          color: 'var(--voca-state-ready)',
                        }}
                      >
                        On this device
                      </span>
                    )}
                    {progress !== undefined && (
                      <span
                        className="font-mono-code text-[11px] px-2 py-0.5 rounded-full"
                        style={{
                          backgroundColor: 'var(--voca-surface-subtle)',
                          color: 'var(--voca-teal-text)',
                        }}
                      >
                        Downloading {progress}%
                      </span>
                    )}
                  </div>
                  <p className="text-xs mt-1" style={{ color: 'var(--voca-text-muted)' }}>
                    {hint} · {model.description}
                  </p>
                </div>
              </div>

              <div className="flex items-center gap-4 shrink-0">
                {composite !== null && (
                  <span
                    className="font-mono-code text-xs font-semibold px-2 py-0.5 rounded-md"
                    style={{
                      backgroundColor:
                        tier === 'studio' ? 'var(--voca-teal-soft)' : 'var(--voca-surface-subtle)',
                      color: tier === 'studio' ? 'var(--voca-teal-text)' : 'var(--voca-text)',
                      border: '1px solid var(--voca-border)',
                    }}
                  >
                    {composite}
                  </span>
                )}
                <SpeedBars speed={model.speed} />
                <span
                  className="font-mono-code text-xs min-w-[54px] text-right"
                  style={{ color: 'var(--voca-text-muted)' }}
                >
                  {model.sizeLabel}
                </span>
              </div>
            </button>
          );
        })}
      </div>

      {/* Expandable Full Catalog */}
      <div className="w-full text-left">
        <button
          type="button"
          onClick={() => setShowAll((v) => !v)}
          className="w-full px-4 py-2.5 rounded-xl flex items-center justify-between text-xs font-medium cursor-pointer transition-colors"
          style={{
            backgroundColor: 'var(--voca-surface)',
            color: 'var(--voca-text-muted)',
            border: '1px dashed var(--voca-border-strong)',
          }}
        >
          <span>Browse all {catalog.length} models</span>
          {showAll ? <ChevronUp size={15} /> : <ChevronDown size={15} />}
        </button>

        {showAll && (
          <div
            className="mt-2 rounded-2xl max-h-56 overflow-y-auto divide-y"
            style={{
              backgroundColor: 'var(--voca-surface)',
              border: '1px solid var(--voca-border)',
            }}
          >
            {sortedAll.map((model) => {
              const isSelected = selectedStarterId === model.id;
              const isInstalled = installedModelIds.includes(model.id);
              const score = getCompositeScore(model, selectedLanguages);
              return (
                <button
                  key={model.id}
                  type="button"
                  onClick={() => onSelectStarter(model.id)}
                  className="w-full px-4 py-2.5 flex items-center justify-between gap-3 text-left cursor-pointer transition-colors"
                  style={{
                    backgroundColor: isSelected ? 'var(--voca-teal-soft)' : 'transparent',
                    borderColor: 'var(--voca-border)',
                  }}
                >
                  <div className="min-w-0 flex items-center gap-2.5">
                    <span
                      className="w-4 h-4 rounded-full flex items-center justify-center shrink-0"
                      style={{
                        backgroundColor: isSelected ? 'var(--voca-teal)' : 'transparent',
                        color: '#0B0C0F',
                        border: isSelected ? 'none' : '1px solid var(--voca-border-strong)',
                      }}
                    >
                      {isSelected && <Check size={10} strokeWidth={2.5} />}
                    </span>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span
                          className="text-xs font-semibold truncate"
                          style={{ color: 'var(--voca-text)' }}
                        >
                          {model.name}
                        </span>
                        {isInstalled && (
                          <span
                            className="text-[10px] px-1.5 py-0.5 rounded-full"
                            style={{
                              backgroundColor: 'rgba(52, 211, 153, 0.16)',
                              color: 'var(--voca-state-ready)',
                            }}
                          >
                            Installed
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] truncate" style={{ color: 'var(--voca-text-muted)' }}>
                        {model.description}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-3 shrink-0">
                    <span
                      className="font-mono-code text-xs"
                      style={{ color: 'var(--voca-text-muted)' }}
                    >
                      {score ?? '—'}
                    </span>
                    <span
                      className="font-mono-code text-xs min-w-[50px] text-right"
                      style={{ color: 'var(--voca-text-subtle)' }}
                    >
                      {model.sizeLabel}
                    </span>
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
