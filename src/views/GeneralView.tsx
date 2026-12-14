import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Check, ChevronDown, Search, X } from 'lucide-react';
import { SectionPanel, SettingRow, ToggleSwitch } from '../components/SettingsPrimitives';
import { ShortcutRecorder } from '../components/ShortcutRecorder';
import {
  ALL_SPOKEN_LANGUAGES,
  getLanguageMeta,
  searchLanguages,
} from '../data/languages';
import { buildDefaultModelConfig, getEngineLabel, getModelById } from '../data/modelsCatalog';
import { useModelStore } from '../stores/modelStore';
import { useSettingsStore } from '../stores/settingsStore';
import type { ShortcutBehavior } from '../types/voca';

const BEHAVIOR_OPTIONS: { value: ShortcutBehavior; label: string; hint: string }[] = [
  {
    value: 'smart',
    label: 'Smart (Hold or Tap)',
    hint: 'Hold to record and release to stop, or tap once to toggle on and off',
  },
  {
    value: 'hold',
    label: 'Hold only',
    hint: 'Hold shortcut while speaking; release to transcribe and paste',
  },
  {
    value: 'toggle',
    label: 'Toggle only',
    hint: 'Tap once to start recording, tap again to stop and paste',
  },
];

export const GeneralView: React.FC = () => {
  const settings = useSettingsStore((s) => s.settings);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const updateActiveModelConfig = useSettingsStore((s) => s.updateActiveModelConfig);
  const toggleSelectedLanguage = useSettingsStore((s) => s.toggleSelectedLanguage);
  const setSelectedLanguages = useSettingsStore((s) => s.setSelectedLanguages);
  const setActiveNav = useSettingsStore((s) => s.setActiveNav);
  const catalog = useModelStore((s) => s.catalog);

  const activeModel = getModelById(catalog, settings.selectedModelId) ?? catalog[0];
  const activeModelConfig =
    settings.modelConfigs[activeModel.id] ?? buildDefaultModelConfig(activeModel);
  const canAutoDetectInputLanguage = activeModel.capabilities.languageDetection;
  const effectiveInputLanguage =
    activeModelConfig.inputLanguage === 'auto' && !canAutoDetectInputLanguage
      ? settings.selectedLanguages.find((language) =>
          activeModel.supportedLanguages.includes(language),
        ) ?? activeModel.supportedLanguages[0] ?? 'auto'
      : activeModelConfig.inputLanguage;

  const [langQuery, setLangQuery] = useState('');
  const [primaryLangOpen, setPrimaryLangOpen] = useState(false);
  const [primaryLangQuery, setPrimaryLangQuery] = useState('');
  const primaryLangRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!primaryLangOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (primaryLangRef.current && !primaryLangRef.current.contains(e.target as Node)) {
        setPrimaryLangOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setPrimaryLangOpen(false);
    };
    window.addEventListener('mousedown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [primaryLangOpen]);

  const filteredLanguages = useMemo(
    () => searchLanguages(langQuery, ALL_SPOKEN_LANGUAGES),
    [langQuery]
  );

  const modelLanguagePool = useMemo(
    () =>
      activeModel.supportedLanguages.map((code) => ({
        code,
        meta: getLanguageMeta(code),
      })),
    [activeModel.supportedLanguages]
  );

  const filteredModelLanguages = useMemo(
    () => searchLanguages(primaryLangQuery, modelLanguagePool),
    [modelLanguagePool, primaryLangQuery]
  );

  const g = settings.general;
  const updateGeneral = (patch: Partial<typeof g>) => {
    updateSettings((prev) => ({
      ...prev,
      general: { ...prev.general, ...patch },
    }));
  };

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1
          className="font-display text-4xl leading-tight tracking-[-0.02em]"
          style={{ color: 'var(--voca-text)' }}
        >
          General
        </h1>
        <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
          Configure your dictation languages, shortcut behavior, cancellation rules, and active model settings.
        </p>
      </div>

      {/* Dictation Languages (moved from Models into General Settings) */}
      <SectionPanel
        title="Dictation Languages"
        description="Choose the languages you dictate in. Models are scored across your selected languages (if more than 5 are selected, Models displays your overall average score)."
        rightSlot={
          <div className="flex items-center gap-2.5 whitespace-nowrap shrink-0">
            <span
              className="font-mono-code text-xs"
              style={{ color: 'var(--voca-text-muted)' }}
            >
              {settings.selectedLanguages.length} selected
            </span>
            {(settings.selectedLanguages.length > 1 ||
              settings.selectedLanguages[0] !== 'en') && (
              <>
                <span style={{ color: 'var(--voca-border-strong)' }} aria-hidden="true">
                  ·
                </span>
                <button
                  type="button"
                  onClick={() => setSelectedLanguages(['en'])}
                  title="Reset to English"
                  className="text-xs font-medium cursor-pointer hover:underline"
                  style={{ color: 'var(--voca-teal-text)' }}
                >
                  Reset
                </button>
              </>
            )}
          </div>
        }
      >
        <div className="px-5 py-3 flex items-center gap-2.5">
          <Search size={15} style={{ color: 'var(--voca-text-subtle)' }} />
          <input
            type="text"
            value={langQuery}
            onChange={(e) => setLangQuery(e.target.value)}
            placeholder={`Search ${ALL_SPOKEN_LANGUAGES.length} languages (e.g. English, Farsi, 粵語, Urdu)...`}
            className="w-full bg-transparent outline-none text-sm"
            style={{ color: 'var(--voca-text)' }}
          />
          {langQuery && (
            <button
              type="button"
              onClick={() => setLangQuery('')}
              className="text-xs cursor-pointer"
              style={{ color: 'var(--voca-text-muted)' }}
            >
              Clear
            </button>
          )}
        </div>

        <div className="p-4 max-h-72 overflow-y-auto grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2">
          {filteredLanguages.map(({ code, meta }) => {
            const active = settings.selectedLanguages.includes(code);
            return (
              <button
                key={code}
                type="button"
                onClick={() => toggleSelectedLanguage(code)}
                className="px-3 py-2.5 rounded-xl text-left flex items-center justify-between gap-2 cursor-pointer transition-colors"
                style={{
                  backgroundColor: active ? 'var(--voca-teal-soft)' : 'var(--voca-surface-subtle)',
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
                      style={{ color: active ? 'var(--voca-text)' : 'var(--voca-text)' }}
                    >
                      {meta.nativeName}
                    </span>
                    {meta.direction === 'rtl' && (
                      <span
                        className="font-mono-code text-xs px-1.5 py-0.5 rounded"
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
                    style={{ color: active ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)' }}
                  >
                    {meta.name} · <span className="font-mono-code">{code}</span>
                  </div>
                </div>

                <span
                  className="w-5 h-5 rounded-full flex items-center justify-center shrink-0"
                  style={{
                    backgroundColor: active ? 'var(--voca-teal)' : 'transparent',
                    color: '#0B0C0F',
                    border: active ? 'none' : '1px solid var(--voca-border-strong)',
                  }}
                >
                  {active && <Check size={12} strokeWidth={2.5} />}
                </span>
              </button>
            );
          })}
        </div>
      </SectionPanel>

      {/* Shortcuts & Behavior */}
      <SectionPanel
        title="Dictation Shortcut"
        description="Customize how you trigger, hold, and cancel transcription."
      >
        <SettingRow
          label="Transcribe shortcut"
          description="Global shortcut that starts or holds voice capture. Supports modifier-only keys (e.g. Right Alt, Option, Fn)."
        >
          <ShortcutRecorder
            value={g.transcribeShortcut}
            defaultValue="Ctrl+Shift+Space"
            onChange={(next) => updateGeneral({ transcribeShortcut: next })}
          />
        </SettingRow>

        <SettingRow
          label="Shortcut behavior"
          description={BEHAVIOR_OPTIONS.find((b) => b.value === g.shortcutBehavior)?.hint}
        >
          <div className="inline-flex rounded-xl p-1 gap-1" style={{ backgroundColor: 'var(--voca-surface-subtle)' }}>
            {BEHAVIOR_OPTIONS.map((opt) => {
              const active = g.shortcutBehavior === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => updateGeneral({ shortcutBehavior: opt.value })}
                  className="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer transition-colors"
                  style={{
                    backgroundColor: active ? 'var(--voca-surface)' : 'transparent',
                    color: active ? 'var(--voca-text)' : 'var(--voca-text-muted)',
                    border: active ? '1px solid var(--voca-border-strong)' : '1px solid transparent',
                  }}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </SettingRow>

        <SettingRow
          label="Cancel shortcut"
          description="Aborts active recording without inserting text."
        >
          <ShortcutRecorder
            value={g.cancelShortcut}
            defaultValue="Escape"
            onChange={(next) => updateGeneral({ cancelShortcut: next })}
          />
        </SettingRow>

        <SettingRow
          label="Cancel when pressing cancel shortcut"
          description="Immediately discard audio if the cancel key is pressed."
        >
          <ToggleSwitch
            label="Cancel on cancel shortcut"
            checked={g.cancelOnShortcut}
            onChange={(val) => updateGeneral({ cancelOnShortcut: val })}
          />
        </SettingRow>

        <SettingRow
          label="Cancel on accidental short tap (< 250ms)"
          description="Prevents false triggers when holding Push-to-Talk briefly."
        >
          <ToggleSwitch
            label="Cancel on short tap"
            checked={g.cancelOnShortTap}
            onChange={(val) => updateGeneral({ cancelOnShortTap: val })}
          />
        </SettingRow>

        <SettingRow
          label="Cancel when active window changes"
          description="Discards capture if you switch apps mid-sentence."
        >
          <ToggleSwitch
            label="Cancel on focus change"
            checked={g.cancelOnFocusChange}
            onChange={(val) => updateGeneral({ cancelOnFocusChange: val })}
          />
        </SettingRow>
      </SectionPanel>

      {/* Dynamic Model-Specific Settings */}
      <SectionPanel
        title={`Model Settings — ${activeModel.name}`}
        description={`Tailored configuration for the ${getEngineLabel(activeModel.engine)} backend.`}
        rightSlot={
          <div className="flex items-center gap-2">
            <span
              className="font-mono-code text-xs px-2.5 py-1 rounded-full"
              style={{
                backgroundColor: 'var(--voca-teal-soft)',
                color: 'var(--voca-teal-text)',
              }}
            >
              {getEngineLabel(activeModel.engine)}
            </span>
            <button
              type="button"
              onClick={() => setActiveNav('models')}
              className="text-xs font-medium px-3 py-1.5 rounded-lg cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border)',
              }}
            >
              Switch Model
            </button>
          </div>
        }
      >
        <SettingRow
          label="Compute device"
          description="Hardware backend used for local inference."
        >
          <select
            value={activeModelConfig.computeDevice}
            onChange={(e) =>
              updateActiveModelConfig({
                computeDevice: e.target.value as 'auto' | 'gpu' | 'cpu',
              })
            }
            className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <option value="auto">Auto (Recommended)</option>
            <option value="gpu">GPU (DirectML / CUDA / Metal)</option>
            <option value="cpu">CPU Only</option>
          </select>
        </SettingRow>

        <SettingRow
          label="Primary spoken language"
          description={
            canAutoDetectInputLanguage
              ? 'Choose a language or let the model auto-detect.'
              : 'This model cannot auto-detect. Choose the language you are speaking.'
          }
        >
          <div className="relative" ref={primaryLangRef}>
            <button
              type="button"
              onClick={() => setPrimaryLangOpen((v) => !v)}
              className="inline-flex items-center justify-between gap-2 min-w-[200px] px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: primaryLangOpen
                  ? '1px solid var(--voca-teal)'
                  : '1px solid var(--voca-border-strong)',
              }}
            >
              <span className="truncate">
                {effectiveInputLanguage === 'auto'
                  ? 'Auto-detect'
                  : (() => {
                      const info = getLanguageMeta(effectiveInputLanguage);
                      return `${info.name} (${info.nativeName})`;
                    })()}
              </span>
              <ChevronDown size={13} style={{ color: 'var(--voca-text-muted)' }} />
            </button>

            {primaryLangOpen && (
              <div
                className="absolute right-0 mt-1.5 w-72 rounded-xl overflow-hidden z-40"
                style={{
                  backgroundColor: 'var(--voca-surface)',
                  border: '1px solid var(--voca-border-strong)',
                  boxShadow: 'var(--voca-shadow-lg)',
                }}
              >
                <div
                  className="px-3 py-2 flex items-center gap-2"
                  style={{ borderBottom: '1px solid var(--voca-border)' }}
                >
                  <Search size={13} style={{ color: 'var(--voca-text-subtle)' }} />
                  <input
                    type="text"
                    value={primaryLangQuery}
                    onChange={(e) => setPrimaryLangQuery(e.target.value)}
                    placeholder={`Search ${activeModel.supportedLanguages.length} model languages...`}
                    autoFocus
                    className="w-full bg-transparent outline-none text-xs"
                    style={{ color: 'var(--voca-text)' }}
                  />
                  {primaryLangQuery && (
                    <button
                      type="button"
                      onClick={() => setPrimaryLangQuery('')}
                      aria-label="Clear primary language search"
                      className="cursor-pointer"
                      style={{ color: 'var(--voca-text-subtle)' }}
                    >
                      <X size={12} />
                    </button>
                  )}
                </div>

                <div className="max-h-60 overflow-y-auto p-1 flex flex-col gap-0.5">
                  {canAutoDetectInputLanguage && (
                    <button
                      type="button"
                      onClick={() => {
                        updateActiveModelConfig({ inputLanguage: 'auto' });
                        setPrimaryLangOpen(false);
                        setPrimaryLangQuery('');
                      }}
                      className="w-full px-2.5 py-1.5 rounded-lg flex items-center justify-between text-xs text-left cursor-pointer hover:bg-[var(--voca-surface-subtle)]"
                      style={{
                        backgroundColor:
                          effectiveInputLanguage === 'auto'
                            ? 'var(--voca-teal-soft)'
                            : 'transparent',
                        color:
                          effectiveInputLanguage === 'auto'
                            ? 'var(--voca-teal-text)'
                            : 'var(--voca-text)',
                      }}
                    >
                      <span className="font-medium">Auto-detect</span>
                      {effectiveInputLanguage === 'auto' && <Check size={12} />}
                    </button>
                  )}

                  {filteredModelLanguages.map(({ code, meta }) => {
                    const selected = effectiveInputLanguage === code;
                    return (
                      <button
                        key={code}
                        type="button"
                        onClick={() => {
                          updateActiveModelConfig({ inputLanguage: code });
                          setPrimaryLangOpen(false);
                          setPrimaryLangQuery('');
                        }}
                        className="w-full px-2.5 py-1.5 rounded-lg flex items-center justify-between gap-2 text-xs text-left cursor-pointer hover:bg-[var(--voca-surface-subtle)]"
                        style={{
                          backgroundColor: selected ? 'var(--voca-teal-soft)' : 'transparent',
                          color: selected ? 'var(--voca-teal-text)' : 'var(--voca-text)',
                        }}
                      >
                        <span className="truncate">
                          {meta.name}{' '}
                          <span style={{ color: 'var(--voca-text-muted)' }}>
                            ({meta.nativeName})
                          </span>
                        </span>
                        {selected && <Check size={12} className="shrink-0" />}
                      </button>
                    );
                  })}

                  {filteredModelLanguages.length === 0 && (
                    <div
                      className="px-3 py-3 text-xs text-center"
                      style={{ color: 'var(--voca-text-muted)' }}
                    >
                      No model languages match &ldquo;{primaryLangQuery}&rdquo;
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>
        </SettingRow>

        {activeModel.translates && (
          <SettingRow
            label="Translate speech to English"
            description="Automatically translate non-English speech during transcription."
          >
            <ToggleSwitch
              label="Translate speech to English"
              checked={activeModelConfig.translateToEnglish}
              onChange={(val) => updateActiveModelConfig({ translateToEnglish: val })}
            />
          </SettingRow>
        )}

        {activeModel.livePreview && (
          <>
            <SettingRow
              label="Live streaming preview"
              description="Emit partial words while you are still speaking."
            >
              <ToggleSwitch
                label="Live streaming preview"
                checked={activeModelConfig.livePreviewEnabled}
                onChange={(val) => updateActiveModelConfig({ livePreviewEnabled: val })}
              />
            </SettingRow>
            <SettingRow
              label="Streaming chunk latency"
              description={`Emit partial frames every ${activeModelConfig.chunkLatencyMs} ms.`}
            >
              <input
                type="range"
                min={120}
                max={600}
                step={20}
                value={activeModelConfig.chunkLatencyMs}
                onChange={(e) =>
                  updateActiveModelConfig({ chunkLatencyMs: Number(e.target.value) })
                }
                className="w-40 accent-[#00D4B4] cursor-pointer"
              />
            </SettingRow>
          </>
        )}

        {activeModel.engine === 'audio-llm' && (
          <>
            <SettingRow
              label="Model quantization"
              description="Balance VRAM footprint against transcription fidelity."
            >
              <select
                value={activeModelConfig.quantization}
                onChange={(e) =>
                  updateActiveModelConfig({
                    quantization: e.target.value as 'Q4_K_M' | 'Q8_0' | 'FP16',
                  })
                }
                className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text)',
                  border: '1px solid var(--voca-border-strong)',
                }}
              >
                <option value="Q4_K_M">Q4_K_M (Smallest memory)</option>
                <option value="Q8_0">Q8_0 (Balanced)</option>
                <option value="FP16">FP16 (Maximum accuracy)</option>
              </select>
            </SettingRow>
            <SettingRow
              label="Smart punctuation & casing"
              description="Use the audio-LLM decoder for natural sentence formatting."
            >
              <ToggleSwitch
                label="Smart punctuation"
                checked={activeModelConfig.smartPunctuation}
                onChange={(val) => updateActiveModelConfig({ smartPunctuation: val })}
              />
            </SettingRow>
            <SettingRow
              label="Vocabulary / style hint"
              description="Optional context words, product names, or formatting bias."
            >
              <input
                type="text"
                value={activeModelConfig.stylePrompt}
                onChange={(e) => updateActiveModelConfig({ stylePrompt: e.target.value })}
                placeholder="e.g. Voca, Tauri, Rust, TypeScript"
                className="w-60 px-3 py-1.5 rounded-lg text-xs outline-none"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text)',
                  border: '1px solid var(--voca-border-strong)',
                }}
              />
            </SettingRow>
          </>
        )}

        {activeModel.engine === 'whisper-ggml' && (
          <>
            <SettingRow
              label="Beam search width"
              description={`Current beam size: ${activeModelConfig.beamSize} (higher improves accuracy, slower)`}
            >
              <input
                type="range"
                min={1}
                max={5}
                step={1}
                value={activeModelConfig.beamSize}
                onChange={(e) =>
                  updateActiveModelConfig({ beamSize: Number(e.target.value) })
                }
                className="w-40 accent-[#00D4B4] cursor-pointer"
              />
            </SettingRow>
            <SettingRow
              label="Sampling temperature"
              description={`Current temperature: ${activeModelConfig.temperature.toFixed(1)}`}
            >
              <input
                type="range"
                min={0}
                max={1}
                step={0.1}
                value={activeModelConfig.temperature}
                onChange={(e) =>
                  updateActiveModelConfig({ temperature: Number(e.target.value) })
                }
                className="w-40 accent-[#00D4B4] cursor-pointer"
              />
            </SettingRow>
            <SettingRow
              label="Silero VAD pre-filter"
              description="Skip silent segments before Whisper decoding to prevent hallucinations."
            >
              <ToggleSwitch
                label="Silero VAD pre-filter"
                checked={activeModelConfig.vadFilter}
                onChange={(val) => updateActiveModelConfig({ vadFilter: val })}
              />
            </SettingRow>
            <SettingRow
              label="Initial prompt"
              description="Seed Whisper with custom jargon or proper nouns."
            >
              <input
                type="text"
                value={activeModelConfig.initialPrompt}
                onChange={(e) => updateActiveModelConfig({ initialPrompt: e.target.value })}
                placeholder="Custom vocabulary..."
                className="w-60 px-3 py-1.5 rounded-lg text-xs outline-none"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text)',
                  border: '1px solid var(--voca-border-strong)',
                }}
              />
            </SettingRow>
          </>
        )}

        {(activeModel.engine === 'onnx-tdt' || activeModel.engine === 'onnx-ctc') && (
          <>
            <SettingRow
              label="Decoding strategy"
              description="Greedy is fastest; Modified Beam searches alternative paths."
            >
              <select
                value={activeModelConfig.decodingStrategy}
                onChange={(e) =>
                  updateActiveModelConfig({
                    decodingStrategy: e.target.value as 'greedy' | 'beam',
                  })
                }
                className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
                style={{
                  backgroundColor: 'var(--voca-surface-subtle)',
                  color: 'var(--voca-text)',
                  border: '1px solid var(--voca-border-strong)',
                }}
              >
                <option value="greedy">Greedy Search (Fastest)</option>
                <option value="beam">Modified Beam Search</option>
              </select>
            </SettingRow>
            <SettingRow
              label="Inverse text normalization (ITN)"
              description="Format spoken numbers, dates, and currency automatically."
            >
              <ToggleSwitch
                label="Inverse text normalization"
                checked={activeModelConfig.itn}
                onChange={(val) => updateActiveModelConfig({ itn: val })}
              />
            </SettingRow>
            <SettingRow
              label="Word-level timestamps"
              description="Retain per-token timing offsets for editing."
            >
              <ToggleSwitch
                label="Word-level timestamps"
                checked={activeModelConfig.wordTimestamps}
                onChange={(val) => updateActiveModelConfig({ wordTimestamps: val })}
              />
            </SettingRow>
            <SettingRow
              label="CPU worker threads"
              description={`Using ${activeModelConfig.cpuThreads} inference threads`}
            >
              <input
                type="range"
                min={1}
                max={12}
                step={1}
                value={activeModelConfig.cpuThreads}
                onChange={(e) =>
                  updateActiveModelConfig({ cpuThreads: Number(e.target.value) })
                }
                className="w-40 accent-[#00D4B4] cursor-pointer"
              />
            </SettingRow>
          </>
        )}
      </SectionPanel>
    </div>
  );
};
