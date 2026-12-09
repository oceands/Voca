import React, { useMemo, useState } from 'react';
import { CheckCircle2, Eye, EyeOff, Loader2, Sparkles, Volume2, Wand2, XCircle } from 'lucide-react';
import { SectionPanel, SettingRow, ToggleSwitch } from '../components/SettingsPrimitives';
import { getModelById } from '../data/modelsCatalog';
import { bridge } from '../lib/bridge';
import { useModelStore } from '../stores/modelStore';
import { usePipelineStore } from '../stores/pipelineStore';
import { useSettingsStore } from '../stores/settingsStore';
import type {
  LlmPromptPreset,
  LlmTestResult,
  OverlayPosition,
  PasteMethod,
  UnloadPolicy,
} from '../types/voca';

const LLM_PROVIDER_PRESETS: {
  id: string;
  label: string;
  endpoint: string;
  defaultModel: string;
}[] = [
    {
      id: 'groq',
      label: 'Groq (Fastest)',
      endpoint: 'https://api.groq.com/openai/v1',
      defaultModel: 'llama-3.3-70b-versatile',
    },
    {
      id: 'openai',
      label: 'OpenAI',
      endpoint: 'https://api.openai.com/v1',
      defaultModel: 'gpt-4o-mini',
    },
    {
      id: 'openrouter',
      label: 'OpenRouter',
      endpoint: 'https://openrouter.ai/api/v1',
      defaultModel: 'openai/gpt-4o-mini',
    },
    {
      id: 'gemini',
      label: 'Gemini (OpenAI-compat)',
      endpoint: 'https://generativelanguage.googleapis.com/v1beta/openai',
      defaultModel: 'gemini-2.5-flash',
    },
    {
      id: 'custom',
      label: 'Custom Endpoint',
      endpoint: '',
      defaultModel: '',
    },
  ];

const LLM_PROMPT_PRESETS: { value: LlmPromptPreset; label: string }[] = [
  { value: 'clean', label: 'Clean & Punctuate' },
  { value: 'email', label: 'Professional Email' },
  { value: 'bullets', label: 'Bullet Points' },
  { value: 'custom', label: 'Custom Prompt' },
];

const OVERLAY_POSITIONS: { value: OverlayPosition; label: string }[] = [
  { value: 'bottom-center', label: 'Bottom Center' },
  { value: 'top-center', label: 'Top Center' },
  { value: 'bottom-right', label: 'Bottom Right' },
  { value: 'bottom-left', label: 'Bottom Left' },
  { value: 'near-cursor', label: 'Near Cursor' },
  { value: 'hidden', label: 'Hidden' },
];

export const AdvancedView: React.FC = () => {
  const settings = useSettingsStore((s) => s.settings);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const catalog = useModelStore((s) => s.catalog);
  const modelLoadedInMemory = useModelStore((s) => s.modelLoadedInMemory);
  const unloadModelNow = useModelStore((s) => s.unloadModelNow);
  const audioDevices = usePipelineStore((s) => s.audioDevices);
  const triggerOverlayTest = usePipelineStore((s) => s.triggerOverlayTest);

  const activeModel = getModelById(catalog, settings.selectedModelId) ?? catalog[0];

  const adv = settings.advanced;
  const [showApiKey, setShowApiKey] = useState(false);
  const [testingLlm, setTestingLlm] = useState(false);
  const [llmTestResult, setLlmTestResult] = useState<LlmTestResult | null>(null);

  const selectedProviderId = useMemo(() => {
    const normalized = (adv.llmEndpoint ?? '').trim().replace(/\/+$/, '');
    const found = LLM_PROVIDER_PRESETS.find((p) => p.id !== 'custom' && p.endpoint === normalized);
    return found ? found.id : 'custom';
  }, [adv.llmEndpoint]);

  const handleSelectProvider = (providerId: string) => {
    setLlmTestResult(null);
    const preset = LLM_PROVIDER_PRESETS.find((p) => p.id === providerId);
    if (!preset || preset.id === 'custom') {
      if (selectedProviderId !== 'custom') {
        updateAdvanced({ llmEndpoint: '' });
      }
      return;
    }
    updateAdvanced({
      llmEndpoint: preset.endpoint,
      llmModel: preset.defaultModel,
    });
  };

  const handleTestLlmConnection = async () => {
    setTestingLlm(true);
    setLlmTestResult(null);
    try {
      const res = await bridge.testLlmConnection(
        adv.llmEndpoint ?? '',
        adv.llmModel ?? '',
        adv.llmApiKey ?? ''
      );
      setLlmTestResult(res);
    } catch (err) {
      setLlmTestResult({
        ok: false,
        latencyMs: 0,
        message: err instanceof Error ? err.message : String(err),
        sample: null,
      });
    } finally {
      setTestingLlm(false);
    }
  };

  const updateAdvanced = (patch: Partial<typeof adv>) => {
    updateSettings((prev) => ({
      ...prev,
      advanced: { ...prev.advanced, ...patch },
    }));
  };

  const updateExperimental = (patch: Partial<typeof adv.experimental>) => {
    updateSettings((prev) => ({
      ...prev,
      advanced: {
        ...prev.advanced,
        experimental: { ...prev.advanced.experimental, ...patch },
      },
    }));
  };

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h1
          className="font-display text-4xl leading-tight tracking-[-0.02em]"
          style={{ color: 'var(--voca-text)' }}
        >
          Advanced
        </h1>
        <p className="text-sm mt-1" style={{ color: 'var(--voca-text-muted)' }}>
          Startup behavior, overlay placement, memory management, expert audio controls, and experimental features.
        </p>
      </div>

      {/* Startup & Tray */}
      <SectionPanel title="Startup &amp; System Tray">
        <SettingRow
          label="Start hidden"
          description="Launch Voca silently in the background without opening the main window."
        >
          <ToggleSwitch
            label="Start hidden"
            checked={adv.startHidden}
            onChange={(val) => updateAdvanced({ startHidden: val })}
          />
        </SettingRow>

        <SettingRow
          label="Launch on startup"
          description="Automatically start Voca when you sign in to your computer."
        >
          <ToggleSwitch
            label="Launch on startup"
            checked={adv.launchOnStartup}
            onChange={(val) => updateAdvanced({ launchOnStartup: val })}
          />
        </SettingRow>

        <SettingRow
          label="Show tray"
          description="Keep the Acoustic Blossom icon in your system tray / menubar for quick access."
        >
          <ToggleSwitch
            label="Show tray"
            checked={adv.showTray}
            onChange={(val) => updateAdvanced({ showTray: val })}
          />
        </SettingRow>
      </SectionPanel>

      {/* Audio Chimes & Mute */}
      <SectionPanel
        title="Audio Feedback &amp; Output Mute"
        description="Play subtle confirmation chimes when dictation begins or finishes, and optionally mute system speakers while speaking."
        rightSlot={
          <button
            type="button"
            onClick={() => {
              bridge.playTestChime('start', adv.audioFeedbackVolume ?? 0.7).catch(() => undefined);
            }}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <Volume2 size={13} />
            <span>Test Chime</span>
          </button>
        }
      >
        <SettingRow
          label="Audio chimes"
          description="Play start and stop chimes when microphone capture begins and finishes."
        >
          <ToggleSwitch
            label="Audio chimes"
            checked={adv.audioFeedbackEnabled ?? true}
            onChange={(val) => updateAdvanced({ audioFeedbackEnabled: val })}
          />
        </SettingRow>

        <SettingRow
          label="Chime volume"
          description={`Playback level: ${Math.round((adv.audioFeedbackVolume ?? 0.7) * 100)}%`}
        >
          <input
            type="range"
            min={0.1}
            max={1.0}
            step={0.05}
            value={adv.audioFeedbackVolume ?? 0.7}
            onChange={(e) => updateAdvanced({ audioFeedbackVolume: Number(e.target.value) })}
            className="w-40 accent-[#00D4B4] cursor-pointer"
          />
        </SettingRow>

        <SettingRow
          label="Mute system audio while recording"
          description="Temporarily mutes speakers during dictation and restores your previous mute state afterward."
        >
          <ToggleSwitch
            label="Mute system audio while recording"
            checked={adv.muteWhileRecording ?? false}
            onChange={(val) => updateAdvanced({ muteWhileRecording: val })}
          />
        </SettingRow>
      </SectionPanel>

      {/* Overlay Position */}
      <SectionPanel
        title="Overlay Position"
        description="Choose where the floating dictation pill appears while capturing speech."
        rightSlot={
          <button
            type="button"
            onClick={triggerOverlayTest}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <Eye size={13} />
            <span>Test Overlay</span>
          </button>
        }
      >
        <div className="p-5 grid grid-cols-3 gap-2.5">
          {OVERLAY_POSITIONS.map((pos) => {
            const active = adv.overlayPosition === pos.value;
            return (
              <button
                key={pos.value}
                type="button"
                onClick={() => updateAdvanced({ overlayPosition: pos.value })}
                className="px-3 py-2.5 rounded-xl text-xs font-medium cursor-pointer transition-colors text-left"
                style={{
                  backgroundColor: active ? 'var(--voca-teal-soft)' : 'var(--voca-surface-subtle)',
                  color: active ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
                  border: active
                    ? '1px solid var(--voca-teal)'
                    : '1px solid var(--voca-border)',
                }}
              >
                {pos.label}
              </button>
            );
          })}
        </div>
      </SectionPanel>

      {/* Model Lifecycle */}
      <SectionPanel
        title="Unload Model"
        description="Free RAM/VRAM automatically when Voca has been idle."
      >
        <SettingRow
          label="Idle unload timeout"
          description={`Active model: ${activeModel.name} (${modelLoadedInMemory ? 'Loaded' : 'Unloaded'})`}
        >
          <div className="flex items-center gap-2.5">
            <select
              value={adv.unloadModelPolicy}
              onChange={(e) =>
                updateAdvanced({ unloadModelPolicy: e.target.value as UnloadPolicy })
              }
              className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              <option value="never">Never unload (keep warm)</option>
              <option value="2m">After 2 minutes idle</option>
              <option value="5m">After 5 minutes idle</option>
              <option value="15m">After 15 minutes idle</option>
              <option value="immediate">Immediately after each dictation</option>
            </select>

            <button
              type="button"
              onClick={unloadModelNow}
              disabled={!modelLoadedInMemory}
              className="px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer disabled:opacity-45"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              Unload Now
            </button>
          </div>
        </SettingRow>
      </SectionPanel>

      {/* Expert */}
      <SectionPanel
        title="Expert"
        description="Low-level audio capture, text insertion, and storage overrides."
      >
        <SettingRow
          label="Microphone input device"
          description="Select the hardware capture source for dictation."
        >
          <select
            value={adv.micDevice}
            onChange={(e) => updateAdvanced({ micDevice: e.target.value })}
            className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            {audioDevices.map((dev) => (
              <option key={dev} value={dev}>
                {dev}
              </option>
            ))}
          </select>
        </SettingRow>

        <SettingRow
          label="Text insertion method"
          description="How Voca delivers transcribed text into the focused application."
        >
          <select
            value={adv.pasteMethod}
            onChange={(e) => updateAdvanced({ pasteMethod: e.target.value as PasteMethod })}
            className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            <option value="clipboard-restore">Clipboard Paste + Restore (Recommended)</option>
            <option value="direct-keys">Direct Keystroke Simulation</option>
            <option value="clipboard-only">Copy to Clipboard Only</option>
          </select>
        </SettingRow>

        <SettingRow
          label="VAD silence threshold"
          description={`Voice activity gate sensitivity: ${adv.vadThreshold.toFixed(2)}`}
        >
          <input
            type="range"
            min={0.1}
            max={0.9}
            step={0.05}
            value={adv.vadThreshold}
            onChange={(e) => updateAdvanced({ vadThreshold: Number(e.target.value) })}
            className="w-40 accent-[#00D4B4] cursor-pointer"
          />
        </SettingRow>

        <SettingRow
          label="Models directory"
          description="Local folder where downloaded weights are stored."
        >
          <input
            type="text"
            value={adv.modelsDirectory}
            onChange={(e) => updateAdvanced({ modelsDirectory: e.target.value })}
            className="w-64 px-3 py-1.5 rounded-lg font-mono-code text-xs outline-none"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          />
        </SettingRow>
      </SectionPanel>

      {/* AI Polish (Bring Your Own API) */}
      <SectionPanel
        title="AI Polish (Bring Your Own API)"
        description="Optional OpenAI-compatible cloud cleanup applied after local ASR + Dictionary cleanup. Falls back automatically to the normal transcript on timeout or error."
        rightSlot={
          <span
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium"
            style={{
              backgroundColor: adv.llmPolishEnabled
                ? 'var(--voca-teal-soft)'
                : 'var(--voca-surface-subtle)',
              color: adv.llmPolishEnabled ? 'var(--voca-teal-text)' : 'var(--voca-text-muted)',
              border: '1px solid var(--voca-border)',
            }}
          >
            <Wand2 size={12} />
            <span>{adv.llmPolishEnabled ? 'Enabled' : 'Disabled'}</span>
          </span>
        }
      >
        <SettingRow
          label="Enable AI Polish"
          description="Send cleaned dictation text to your chosen OpenAI-compatible chat completions endpoint before pasting."
        >
          <ToggleSwitch
            label="Enable AI Polish"
            checked={adv.llmPolishEnabled ?? false}
            onChange={(val) => {
              setLlmTestResult(null);
              updateAdvanced({
                llmPolishEnabled: val,
                llmEndpoint:
                  adv.llmEndpoint ??
                  (val ? 'https://api.groq.com/openai/v1' : adv.llmEndpoint),
                llmModel:
                  adv.llmModel ?? (val ? 'llama-3.3-70b-versatile' : adv.llmModel),
              });
            }}
          />
        </SettingRow>

        <SettingRow
          label="Provider preset"
          description="Quick-fill Base URL and recommended fast model, or choose Custom Endpoint."
        >
          <select
            value={selectedProviderId}
            onChange={(e) => handleSelectProvider(e.target.value)}
            className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            {LLM_PROVIDER_PRESETS.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </select>
        </SettingRow>

        <SettingRow
          label="Base URL"
          description="OpenAI-compatible base URL (/chat/completions is appended automatically)."
        >
          <input
            type="url"
            value={adv.llmEndpoint ?? ''}
            onChange={(e) => {
              setLlmTestResult(null);
              updateAdvanced({ llmEndpoint: e.target.value });
            }}
            placeholder="https://api.groq.com/openai/v1"
            className="w-72 px-3 py-1.5 rounded-lg font-mono-code text-xs outline-none"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          />
        </SettingRow>

        <SettingRow
          label="Model ID"
          description="Exact model identifier expected by your API provider."
        >
          <input
            type="text"
            value={adv.llmModel ?? ''}
            onChange={(e) => {
              setLlmTestResult(null);
              updateAdvanced({ llmModel: e.target.value });
            }}
            placeholder="llama-3.3-70b-versatile"
            className="w-72 px-3 py-1.5 rounded-lg font-mono-code text-xs outline-none"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          />
        </SettingRow>

        <SettingRow
          label="API Key"
          description="Stored locally in settings.json; sent only over HTTPS Bearer auth and never written to logs."
        >
          <div className="flex items-center gap-1.5">
            <input
              type={showApiKey ? 'text' : 'password'}
              value={adv.llmApiKey ?? ''}
              onChange={(e) => {
                setLlmTestResult(null);
                updateAdvanced({ llmApiKey: e.target.value });
              }}
              placeholder="sk-..."
              autoComplete="off"
              className="w-60 px-3 py-1.5 rounded-lg font-mono-code text-xs outline-none"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            />
            <button
              type="button"
              onClick={() => setShowApiKey((v) => !v)}
              aria-label={showApiKey ? 'Hide API key' : 'Show API key'}
              className="p-1.5 rounded-lg cursor-pointer"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text-muted)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              {showApiKey ? <EyeOff size={13} /> : <Eye size={13} />}
            </button>
          </div>
        </SettingRow>

        <SettingRow
          label="Prompt preset"
          description="Style applied to polished text. Adapts to the active app when Context-aware formatting is enabled."
        >
          <select
            value={adv.llmPromptPreset ?? 'clean'}
            onChange={(e) =>
              updateAdvanced({ llmPromptPreset: e.target.value as LlmPromptPreset })
            }
            className="px-3 py-1.5 rounded-lg text-xs font-medium outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--voca-surface-subtle)',
              color: 'var(--voca-text)',
              border: '1px solid var(--voca-border-strong)',
            }}
          >
            {LLM_PROMPT_PRESETS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
        </SettingRow>

        {(adv.llmPromptPreset ?? 'clean') === 'custom' && (
          <div className="px-5 pb-4 pt-1 flex flex-col gap-2">
            <label className="text-xs font-medium" style={{ color: 'var(--voca-text-muted)' }}>
              Custom system prompt
            </label>
            <textarea
              rows={3}
              value={adv.llmCustomPrompt ?? ''}
              onChange={(e) => updateAdvanced({ llmCustomPrompt: e.target.value })}
              placeholder="Clean grammar, punctuation, and filler words while keeping technical terms intact. Return ONLY the final text."
              className="w-full px-3 py-2 rounded-xl text-xs outline-none resize-y"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            />
          </div>
        )}

        <SettingRow
          label="Connection check"
          description="Send a tiny 'ping' test request (10s timeout) to verify credentials and latency."
        >
          <div className="flex flex-col items-end gap-1.5">
            <button
              type="button"
              onClick={handleTestLlmConnection}
              disabled={testingLlm}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium cursor-pointer disabled:opacity-50"
              style={{
                backgroundColor: 'var(--voca-surface-subtle)',
                color: 'var(--voca-text)',
                border: '1px solid var(--voca-border-strong)',
              }}
            >
              {testingLlm ? <Loader2 size={13} className="animate-spin" /> : null}
              <span>{testingLlm ? 'Testing…' : 'Test Connection'}</span>
            </button>
            {llmTestResult && (
              <div
                className="inline-flex items-center gap-1.5 text-xs font-medium max-w-xs text-right"
                style={{
                  color: llmTestResult.ok ? 'var(--voca-teal-text)' : 'var(--voca-rose-text)',
                }}
              >
                {llmTestResult.ok ? (
                  <CheckCircle2 size={13} className="shrink-0" />
                ) : (
                  <XCircle size={13} className="shrink-0" />
                )}
                <span>{llmTestResult.message}</span>
              </div>
            )}
          </div>
        </SettingRow>
      </SectionPanel>

      {/* Experimental Features */}
      <SectionPanel
        title="Experimental Features"
        description="Early capabilities under active testing for upcoming releases."
        rightSlot={
          <span
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium"
            style={{
              backgroundColor: 'var(--voca-rose-soft)',
              color: 'var(--voca-rose-text)',
            }}
          >
            <Sparkles size={12} />
            <span>Preview</span>
          </span>
        }
      >
        <SettingRow
          label="Context-aware app formatting"
          description="Adapt tone and casing automatically based on the active app (code editor vs. chat)."
        >
          <ToggleSwitch
            label="Context-aware formatting"
            checked={adv.experimental.contextAwareFormatting}
            onChange={(val) => updateExperimental({ contextAwareFormatting: val })}
          />
        </SettingRow>

        <SettingRow
          label="Automatic filler-word removal"
          description="Strip spoken hesitations like 'um', 'uh', and repeated false starts."
        >
          <ToggleSwitch
            label="Filler-word removal"
            checked={adv.experimental.fillerWordRemoval}
            onChange={(val) => updateExperimental({ fillerWordRemoval: val })}
          />
        </SettingRow>

        <SettingRow
          label="Multi-speaker diarization"
          description="Label distinct speakers when capturing meetings or interviews."
        >
          <ToggleSwitch
            label="Multi-speaker diarization"
            checked={adv.experimental.multiSpeakerDiarization}
            onChange={(val) => updateExperimental({ multiSpeakerDiarization: val })}
          />
        </SettingRow>
      </SectionPanel>
    </div>
  );
};
