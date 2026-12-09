import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowDownToLine,
  Check,
  ChevronDown,
  FolderOpen,
  HelpCircle,
  Languages,
  Radio,
  RefreshCw,
  Search,
  Settings2,
  Trash2,
  X,
} from 'lucide-react';
import {
  ALL_SPOKEN_LANGUAGES,
  getLanguageMeta,
  searchLanguages,
} from '../data/languages';
import {
  computeDynamicBadges,
  getCompositeScore,
  getCoverageCount,
  getModelLanguageScore,
  getScoreTier,
  hasExplicitLanguageScore,
} from '../data/modelsCatalog';
import { bridge } from '../lib/bridge';
import { useModelStore } from '../stores/modelStore';
import { useSettingsStore } from '../stores/settingsStore';
import type { ModelSpec } from '../types/voca';

const SpeedBars: React.FC<{ speed: 1 | 2 | 3 | 4 }> = ({ speed }) => {
  return (
    <div className="flex items-end gap-0.5 h-3.5" aria-label={`Speed ${speed} of 4`}>
      {[1, 2, 3, 4].map((bar) => (
        <span
          key={bar}
          className="w-1 rounded-xs"
          style={{
            height: `${5 + bar * 2}px`,
            backgroundColor:
              bar <= speed ? 'var(--voca-text-muted)' : 'var(--voca-border-strong)',
          }}
        />
      ))}
    </div>
  );
};

const ScorePill: React.FC<{ score?: number | null; emphasize?: boolean; title?: string }> = ({
  score,
  emphasize = false,
  title,
}) => {
  if (score === undefined || score === null) {
    return (
      <span
        title={title}
        className="text-xs font-mono-code"
        style={{ color: 'var(--voca-text-subtle)' }}
      >
        —
      </span>
    );
  }

  const tier = getScoreTier(score);
  let bg = 'var(--voca-surface-subtle)';
  let color = 'var(--voca-text-muted)';
  let border = '1px solid var(--voca-border)';

  if (tier === 'studio') {
    bg = 'var(--voca-teal-soft)';
    color = 'var(--voca-teal-text)';
    border = '1px solid var(--voca-teal)';
  } else if (tier === 'strong') {
    bg = emphasize ? 'var(--voca-text)' : 'var(--voca-surface-subtle)';
    color = emphasize ? 'var(--voca-bg)' : 'var(--voca-text)';
    border = '1px solid var(--voca-border-strong)';
  } else if (tier === 'limited') {
    bg = 'var(--voca-rose-soft)';
    color = 'var(--voca-rose-text)';
    border = '1px solid transparent';
  }

  return (
    <span
      title={title}
      className="inline-flex items-center justify-center min-w-[34px] px-1.5 py-0.5 rounded-md text-xs font-mono-code font-semibold"
      style={{ backgroundColor: bg, color, border }}
    >
      {score}
    </span>
  );
};

export const ModelsView: React.FC = () => {
  const settings = useSettingsStore((s) => s.settings);
  const selectModel = useSettingsStore((s) => s.selectModel);
  const toggleSelectedLanguage = useSettingsStore((s) => s.toggleSelectedLanguage);
  const setActiveNav = useSettingsStore((s) => s.setActiveNav);
  const showToast = useSettingsStore((s) => s.showToast);

  const catalog = useModelStore((s) => s.catalog);
  const computeTier = useModelStore((s) => s.computeTier);
  const installedModelIds = useModelStore((s) => s.installedModelIds);
  const partialModelIds = useModelStore((s) => s.partialModelIds);
  const downloadingModels = useModelStore((s) => s.downloadingModels);
  const downloadModel = useModelStore((s) => s.downloadModel);
  const cancelDownload = useModelStore((s) => s.cancelDownload);
  const discardPartialDownload = useModelStore((s) => s.discardPartialDownload);
  const deleteModel = useModelStore((s) => s.deleteModel);

  const [search, setSearch] = useState('');
  const [onlyLivePreview, setOnlyLivePreview] = useState(false);
  const [onlyTranslates, setOnlyTranslates] = useState(false);
  const [showScoreLegend, setShowScoreLegend] = useState(false);
  const [langPickerOpen, setLangPickerOpen] = useState(false);
  const [langQuery, setLangQuery] = useState('');
  const langPickerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!langPickerOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (langPickerRef.current && !langPickerRef.current.contains(e.target as Node)) {
        setLangPickerOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setLangPickerOpen(false);
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [langPickerOpen]);

  const filteredPickerLanguages = useMemo(
    () => searchLanguages(langQuery, ALL_SPOKEN_LANGUAGES),
    [langQuery]
  );

  const selectedLanguages = settings.selectedLanguages;
  const showPerLanguageCols = selectedLanguages.length <= 5;
  const showAvgCol = selectedLanguages.length >= 2;
  const visibleLangCols = showPerLanguageCols ? selectedLanguages : [];

  const dynamicBadges = useMemo(
    () => computeDynamicBadges(catalog, selectedLanguages, computeTier),
    [catalog, computeTier, selectedLanguages]
  );

  const filteredModels = useMemo(() => {
    const q = search.trim().toLowerCase();
    return catalog.filter((m) => {
      if (onlyLivePreview && !m.livePreview) return false;
      if (onlyTranslates && !m.translates) return false;
      if (!q) return true;
      return (
        m.name.toLowerCase().includes(q) ||
        m.description.toLowerCase().includes(q) ||
        m.engine.toLowerCase().includes(q)
      );
    });
  }, [catalog, onlyLivePreview, onlyTranslates, search]);

  const onComputerModels = useMemo(
    () => filteredModels.filter((m) => installedModelIds.includes(m.id)),
    [filteredModels, installedModelIds]
  );

  const forYourLanguagesModels = useMemo(
    () =>
      filteredModels
        .filter(
          (m) =>
            !installedModelIds.includes(m.id) &&
            selectedLanguages.every((lang) => m.supportedLanguages.includes(lang))
        )
        .sort(
          (a, b) =>
            (getCompositeScore(b, selectedLanguages) ?? 0) -
            (getCompositeScore(a, selectedLanguages) ?? 0)
        ),
    [filteredModels, installedModelIds, selectedLanguages]
  );

  const missingLanguageModels = useMemo(
    () =>
      filteredModels
        .filter(
          (m) =>
            !installedModelIds.includes(m.id) &&
            !selectedLanguages.every((lang) => m.supportedLanguages.includes(lang))
        )
        .sort(
          (a, b) =>
            getCoverageCount(b, selectedLanguages) - getCoverageCount(a, selectedLanguages) ||
            (getCompositeScore(b, selectedLanguages) ?? 0) -
              (getCompositeScore(a, selectedLanguages) ?? 0)
        ),
    [filteredModels, installedModelIds, selectedLanguages]
  );

  // Build responsive grid template:
  // - <= 5 languages: show each language column (+ Avg when >= 2 languages)
  // - > 5 languages: show ONLY the single Avg Score column
  const scoreColsTemplate = [
    visibleLangCols.length > 0 ? `repeat(${visibleLangCols.length}, 46px)` : '',
    showAvgCol ? (showPerLanguageCols ? '54px' : '74px') : '',
  ]
    .filter(Boolean)
    .join(' ');

  const gridTemplateColumns = `minmax(220px, 1fr) ${scoreColsTemplate} 52px 66px 136px`;

  const languageSummaryLabel =
    selectedLanguages.length <= 3
      ? selectedLanguages.map((code) => getLanguageMeta(code).name).join(', ')
      : `${selectedLanguages.length} languages selected`;

  const renderModelRow = (model: ModelSpec, installed: boolean) => {
    const isActive = settings.selectedModelId === model.id;
    const progress = downloadingModels[model.id];
    const isDownloading = progress !== undefined;
    const hasPartial = !installed && partialModelIds.includes(model.id);
    const composite = getCompositeScore(model, selectedLanguages);
    const coverageCount = getCoverageCount(model, selectedLanguages);
    const rowBadges = dynamicBadges[model.id] ?? [];

    return (
      <div
        key={model.id}
        onClick={() => {
          if (installed) selectModel(model.id);
        }}
        className={`px-4 py-3.5 grid items-center gap-3 transition-colors ${
          installed ? 'cursor-pointer' : ''
        }`}
        style={{
          gridTemplateColumns,
          backgroundColor: isActive ? 'var(--voca-surface-subtle)' : 'transparent',
        }}
      >
        {/* Model Name + Badges + Description */}
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            {isActive && (
              <span
                className="w-2 h-2 rounded-full shrink-0"
                style={{ backgroundColor: 'var(--voca-rose)' }}
              />
            )}
            <span className="text-sm font-semibold truncate" style={{ color: 'var(--voca-text)' }}>
              {model.name}
            </span>
            <span
              title={
                model.repo
                  ? `GGUF from Hugging Face (${model.repo})${model.sha256 ? ' • SHA-256 verified' : ''}`
                  : 'Local GGUF inference via transcribe.cpp'
              }
              className="text-xs px-2 py-0.5 rounded-full font-medium"
              style={{
                backgroundColor: 'var(--voca-teal-soft)',
                color: 'var(--voca-teal-text)',
              }}
            >
              Local GGUF
            </span>
            {model.license && (
              <span
                title="Verified permissive model license"
                className="text-xs px-1.5 py-0.5 rounded-md font-mono-code"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text-muted)',
                  border: '1px solid var(--voca-border)',
                }}
              >
                {model.license}
              </span>
            )}
            {rowBadges.map((badge) => (
              <span
                key={badge}
                className="text-xs px-2 py-0.5 rounded-full"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text-muted)',
                  border: '1px solid var(--voca-border)',
                }}
              >
                {badge}
              </span>
            ))}
            {model.livePreview && (
              <span title="Supports live streaming preview" style={{ color: 'var(--voca-teal-text)' }}>
                <Radio size={13} />
              </span>
            )}
            {model.translates && (
              <span title="Supports translation to English" style={{ color: 'var(--voca-text-muted)' }}>
                <Languages size={13} />
              </span>
            )}
            {!showPerLanguageCols && (
              <span
                className="font-mono-code text-xs px-1.5 py-0.5 rounded"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text-muted)',
                }}
              >
                {coverageCount}/{selectedLanguages.length} langs
              </span>
            )}
          </div>
          <p className="text-xs mt-0.5 truncate" style={{ color: 'var(--voca-text-muted)' }}>
            {model.description}
          </p>
        </div>

        {/* Per-Language Scores (only shown when <= 5 languages are selected) */}
        {visibleLangCols.map((lang) => {
          const score = getModelLanguageScore(model, lang);
          const meta = getLanguageMeta(lang);
          const isExplicit = hasExplicitLanguageScore(model, lang);
          const tooltip =
            score === null
              ? `${meta.name}: Not supported`
              : isExplicit
                ? `${meta.name}: ${score}`
                : `${meta.name}: ${score} (estimated from model accuracy)`;
          return (
            <div key={lang} className="flex justify-center">
              <ScorePill score={score} title={tooltip} />
            </div>
          );
        })}

        {/* Average Score (shown for 2–5 languages alongside cols, or as the sole score column for >5 languages) */}
        {showAvgCol && (
          <div className="flex justify-center">
            <ScorePill
              score={composite}
              emphasize
              title={`Average Voca score across ${coverageCount}/${selectedLanguages.length} selected languages`}
            />
          </div>
        )}

        {/* Speed */}
        <div className="flex justify-center">
          <SpeedBars speed={model.speed} />
        </div>

        {/* Size */}
        <div
          className="text-xs font-mono-code text-right"
          style={{ color: 'var(--voca-text-muted)' }}
        >
          {model.sizeLabel}
        </div>

        {/* Download / Use / Active / Delete Controls */}
        <div
          className="flex items-center justify-end gap-1.5"
          onClick={(e) => e.stopPropagation()}
        >
          {installed ? (
            <>
              {isActive ? (
                <span
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-xs font-semibold"
                  style={{
                    backgroundColor: 'var(--voca-rose-soft)',
                    color: 'var(--voca-rose-text)',
                  }}
                >
                  <Check size={12} strokeWidth={2.5} />
                  <span>Active</span>
                </span>
              ) : (
                <button
                  type="button"
                  onClick={() => selectModel(model.id)}
                  className="px-3 py-1 rounded-lg text-xs font-semibold cursor-pointer transition-colors"
                  style={{
                    backgroundColor: 'var(--voca-teal)',
                    color: '#0B0C0F',
                  }}
                >
                  Use
                </button>
              )}

              <button
                type="button"
                onClick={() => deleteModel(model.id)}
                aria-label={`Delete ${model.name}`}
                className="p-1.5 rounded-lg cursor-pointer transition-colors"
                style={{ color: 'var(--voca-text-muted)' }}
              >
                <Trash2 size={14} />
              </button>
            </>
          ) : isDownloading ? (
            <div className="flex items-center gap-1.5 w-full justify-end">
              <div className="flex flex-col items-end gap-1 flex-1 max-w-[78px]">
                <span
                  className="font-mono-code text-xs font-medium"
                  style={{ color: 'var(--voca-teal-text)' }}
                >
                  {progress}%
                </span>
                <div
                  className="w-full h-1 rounded-full overflow-hidden"
                  style={{ backgroundColor: 'var(--voca-surface-subtle)' }}
                >
                  <div
                    className="h-full rounded-full transition-all duration-150"
                    style={{
                      width: `${progress}%`,
                      backgroundColor: 'var(--voca-teal)',
                    }}
                  />
                </div>
              </div>
              <button
                type="button"
                onClick={() => cancelDownload(model.id)}
                aria-label={`Cancel downloading ${model.name}`}
                className="p-1 rounded-lg cursor-pointer"
                style={{ color: 'var(--voca-text-muted)' }}
              >
                <X size={13} />
              </button>
            </div>
          ) : hasPartial ? (
            <div className="flex items-center justify-end gap-1">
              <button
                type="button"
                onClick={() => downloadModel(model.id)}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer transition-colors"
                style={{
                  backgroundColor: 'var(--voca-teal-soft)',
                  color: 'var(--voca-teal-text)',
                  border: '1px solid var(--voca-teal)',
                }}
              >
                <ArrowDownToLine size={12} />
                <span>Resume</span>
              </button>
              <button
                type="button"
                onClick={() => discardPartialDownload(model.id)}
                title="Cancel & remove partial download"
                aria-label={`Cancel partial download for ${model.name}`}
                className="p-1.5 rounded-lg cursor-pointer transition-colors hover:bg-[var(--voca-rose-soft)] hover:text-[var(--voca-rose-text)]"
                style={{ color: 'var(--voca-text-muted)' }}
              >
                <X size={13} />
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => downloadModel(model.id)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer transition-colors"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <ArrowDownToLine size={12} />
              <span>Download</span>
            </button>
          )}
        </div>
      </div>
    );
  };

  return (
    <div className="flex flex-col gap-5">
      {/* Header */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1
            className="font-display text-4xl leading-tight tracking-[-0.02em]"
            style={{ color: 'var(--voca-text)' }}
          >
            Models
          </h1>
          <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
            Download open-source models, compare Voca&apos;s 0–100 scores ({languageSummaryLabel}), and switch anytime.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => {
              bridge.openModelsDir().then((opened) => {
                if (!opened) showToast('Available inside the native Voca .exe');
              });
            }}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <FolderOpen size={13} style={{ color: 'var(--voca-teal-text)' }} />
            <span>Open Models Folder</span>
          </button>

          <div className="relative" ref={langPickerRef}>
            <button
              type="button"
              onClick={() => setLangPickerOpen((v) => !v)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium cursor-pointer"
              style={{
                backgroundColor: langPickerOpen ? 'var(--voca-teal-soft)' : 'var(--voca-surface)',
                color: langPickerOpen ? 'var(--voca-teal-text)' : 'var(--voca-text)',
                border: langPickerOpen
                  ? '1px solid var(--voca-teal)'
                  : '1px solid var(--voca-border-strong)',
              }}
            >
              <Languages size={13} style={{ color: 'var(--voca-teal-text)' }} />
              <span>Spoken Languages ({selectedLanguages.length})</span>
              <ChevronDown size={13} />
            </button>

            {langPickerOpen && (
              <div
                className="absolute right-0 mt-2 w-80 rounded-2xl overflow-hidden z-40"
                style={{
                  backgroundColor: 'var(--voca-surface)',
                  border: '1px solid var(--voca-border-strong)',
                  boxShadow: 'var(--voca-shadow-lg)',
                }}
              >
                <div
                  className="px-3 py-2.5 flex items-center gap-2"
                  style={{ borderBottom: '1px solid var(--voca-border)' }}
                >
                  <Search size={14} style={{ color: 'var(--voca-text-subtle)' }} />
                  <input
                    type="text"
                    value={langQuery}
                    onChange={(e) => setLangQuery(e.target.value)}
                    placeholder={`Search ${ALL_SPOKEN_LANGUAGES.length} languages...`}
                    autoFocus
                    className="w-full bg-transparent outline-none text-xs"
                    style={{ color: 'var(--voca-text)' }}
                  />
                  {langQuery && (
                    <button
                      type="button"
                      onClick={() => setLangQuery('')}
                      aria-label="Clear language search"
                      className="cursor-pointer"
                      style={{ color: 'var(--voca-text-subtle)' }}
                    >
                      <X size={13} />
                    </button>
                  )}
                </div>

                <div className="max-h-64 overflow-y-auto p-1.5 flex flex-col gap-0.5">
                  {filteredPickerLanguages.map(({ code, meta }) => {
                    const active = selectedLanguages.includes(code);
                    return (
                      <button
                        key={code}
                        type="button"
                        onClick={() => toggleSelectedLanguage(code)}
                        className="w-full px-2.5 py-2 rounded-xl flex items-center justify-between gap-2 text-left cursor-pointer transition-colors hover:bg-[var(--voca-surface-subtle)]"
                        style={{
                          backgroundColor: active ? 'var(--voca-teal-soft)' : 'transparent',
                        }}
                      >
                        <div className="min-w-0">
                          <div className="text-xs font-medium truncate" style={{ color: 'var(--voca-text)' }}>
                            {meta.name}{' '}
                            <span style={{ color: 'var(--voca-text-muted)' }}>
                              ({meta.nativeName})
                            </span>
                          </div>
                          <div className="font-mono-code text-[10px]" style={{ color: 'var(--voca-text-subtle)' }}>
                            {code} · {meta.modelCount} models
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
                  {filteredPickerLanguages.length === 0 && (
                    <div className="px-3 py-4 text-xs text-center" style={{ color: 'var(--voca-text-muted)' }}>
                      No languages match &ldquo;{langQuery}&rdquo;
                    </div>
                  )}
                </div>

                <div
                  className="px-3 py-2 flex items-center justify-between text-xs"
                  style={{
                    borderTop: '1px solid var(--voca-border)',
                    backgroundColor: 'var(--voca-surface-subtle)',
                  }}
                >
                  <span style={{ color: 'var(--voca-text-muted)' }}>
                    {selectedLanguages.length} active
                  </span>
                  <button
                    type="button"
                    onClick={() => {
                      setLangPickerOpen(false);
                      setActiveNav('general');
                    }}
                    className="inline-flex items-center gap-1 font-medium cursor-pointer hover:underline"
                    style={{ color: 'var(--voca-teal-text)' }}
                  >
                    <Settings2 size={12} />
                    <span>All settings</span>
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Inline Voca Score Legend */}
      {showScoreLegend && (
        <div
          className="p-4 rounded-2xl flex flex-wrap items-center justify-between gap-3"
          style={{
            backgroundColor: 'var(--voca-surface)',
            border: '1px solid var(--voca-border-strong)',
          }}
        >
          <div className="flex flex-wrap items-center gap-3 text-xs">
            <span className="font-semibold" style={{ color: 'var(--voca-text)' }}>
              Voca Resonance Score (0–100):
            </span>
            <span className="inline-flex items-center gap-1.5" style={{ color: 'var(--voca-text-muted)' }}>
              <ScorePill score={94} /> Studio (90+)
            </span>
            <span className="inline-flex items-center gap-1.5" style={{ color: 'var(--voca-text-muted)' }}>
              <ScorePill score={83} /> Strong (78–89)
            </span>
            <span className="inline-flex items-center gap-1.5" style={{ color: 'var(--voca-text-muted)' }}>
              <ScorePill score={71} /> Usable (62–77)
            </span>
            <span className="inline-flex items-center gap-1.5" style={{ color: 'var(--voca-text-muted)' }}>
              <ScorePill score={55} /> Limited (&lt;62)
            </span>
          </div>
          <button
            type="button"
            onClick={() => setShowScoreLegend(false)}
            className="text-xs font-medium cursor-pointer"
            style={{ color: 'var(--voca-teal-text)' }}
          >
            Hide
          </button>
        </div>
      )}

      {/* Search & Capability Filter Bar + Table */}
      <div
        className="rounded-2xl overflow-hidden"
        style={{
          backgroundColor: 'var(--voca-surface)',
          border: '1px solid var(--voca-border)',
        }}
      >
        <div
          className="px-4 py-3 flex flex-wrap items-center justify-between gap-3"
          style={{ borderBottom: '1px solid var(--voca-border)' }}
        >
          <div className="flex items-center gap-2.5 flex-1 min-w-[200px]">
            <Search size={15} style={{ color: 'var(--voca-text-subtle)' }} />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search models (e.g. Qwen, Nemotron, Parakeet, Whisper)"
              className="w-full bg-transparent outline-none text-sm"
              style={{ color: 'var(--voca-text)' }}
            />
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setOnlyLivePreview((v) => !v)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer transition-colors"
              style={{
                backgroundColor: onlyLivePreview
                  ? 'var(--voca-teal-soft)'
                  : 'var(--voca-surface-subtle)',
                color: onlyLivePreview ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
                border: onlyLivePreview
                  ? '1px solid var(--voca-teal)'
                  : '1px solid var(--voca-border)',
              }}
            >
              <Radio size={13} />
              <span>Live preview</span>
            </button>

            <button
              type="button"
              onClick={() => setOnlyTranslates((v) => !v)}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-xs font-medium cursor-pointer transition-colors"
              style={{
                backgroundColor: onlyTranslates
                  ? 'var(--voca-teal-soft)'
                  : 'var(--voca-surface-subtle)',
                color: onlyTranslates ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
                border: onlyTranslates
                  ? '1px solid var(--voca-teal)'
                  : '1px solid var(--voca-border)',
              }}
            >
              <Languages size={13} />
              <span>Translates</span>
            </button>
          </div>
        </div>

        {/* Column Header */}
        <div
          className="px-4 py-2.5 grid items-center gap-3 text-xs font-medium uppercase tracking-wider"
          style={{
            gridTemplateColumns,
            color: 'var(--voca-text-subtle)',
            borderBottom: '1px solid var(--voca-border)',
          }}
        >
          <span className="inline-flex items-center gap-1.5">
            <span>On This Computer</span>
            <RefreshCw size={12} />
          </span>
          {visibleLangCols.map((lang) => (
            <span key={lang} className="text-center">
              {lang}
            </span>
          ))}
          {showAvgCol && (
            <span className="text-center">
              {showPerLanguageCols ? 'Avg' : `Avg (${selectedLanguages.length})`}
            </span>
          )}
          <span className="text-center">Speed</span>
          <span className="text-right">Size</span>
          <div className="flex justify-end">
            <button
              type="button"
              onClick={() => setShowScoreLegend((s) => !s)}
              title="About Voca's 0–100 language scoring"
              aria-label="Explain Voca language scoring"
              className="p-1 rounded cursor-pointer"
              style={{ color: showScoreLegend ? 'var(--voca-teal-text)' : 'var(--voca-text-subtle)' }}
            >
              <HelpCircle size={14} />
            </button>
          </div>
        </div>

        {/* Section 1: On This Computer */}
        <div className="divide-y" style={{ borderColor: 'var(--voca-border)' }}>
          {onComputerModels.map((model) => renderModelRow(model, true))}
        </div>

        {/* Section 2: For Your Languages */}
        {forYourLanguagesModels.length > 0 && (
          <>
            <div
              className="px-4 py-2 text-xs font-medium uppercase tracking-wider"
              style={{
                color: 'var(--voca-text-subtle)',
                borderTop: '1px solid var(--voca-border)',
                borderBottom: '1px solid var(--voca-border)',
                backgroundColor: 'var(--voca-surface-subtle)',
              }}
            >
              For Your Languages ({selectedLanguages.length <= 5 ? selectedLanguages.join(' + ') : `${selectedLanguages.length} selected`})
            </div>
            <div className="divide-y" style={{ borderColor: 'var(--voca-border)' }}>
              {forYourLanguagesModels.map((model) => renderModelRow(model, false))}
            </div>
          </>
        )}

        {/* Section 3: Missing A Language */}
        {missingLanguageModels.length > 0 && (
          <>
            <div
              className="px-4 py-2 text-xs font-medium uppercase tracking-wider"
              style={{
                color: 'var(--voca-text-subtle)',
                borderTop: '1px solid var(--voca-border)',
                borderBottom: '1px solid var(--voca-border)',
                backgroundColor: 'var(--voca-surface-subtle)',
              }}
            >
              Missing a Language
            </div>
            <div className="divide-y" style={{ borderColor: 'var(--voca-border)' }}>
              {missingLanguageModels.map((model) => renderModelRow(model, false))}
            </div>
          </>
        )}
      </div>
    </div>
  );
};
