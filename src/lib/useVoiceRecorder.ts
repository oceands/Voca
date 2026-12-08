import { useCallback, useEffect, useRef, useState } from 'react';
import { normalizeLanguageCode, toBcp47 } from '../data/languages';
import type { PipelineState } from '../types/voca';

interface SpeechRecognitionAlternativeLike {
  transcript: string;
}

interface SpeechRecognitionResultLike {
  isFinal: boolean;
  0: SpeechRecognitionAlternativeLike;
}

interface SpeechRecognitionEventLike {
  resultIndex: number;
  results: ArrayLike<SpeechRecognitionResultLike>;
}

interface SpeechRecognitionInstanceLike {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((ev: SpeechRecognitionEventLike) => void) | null;
  onerror: (() => void) | null;
  start: () => void;
  stop: () => void;
}

interface UseVoiceRecorderOptions {
  language: string;
  modelName: string;
  onComplete: (text: string, durationSec: number) => void;
  onCancel?: () => void;
}

const SAMPLE_CAPTURED_LINES = [
  'Ship V1 with the right-hand sidebar, downloadable open-source ASR models, and local-first settings storage.',
  'Remind the team that Qwen3-ASR 0.6B and Parakeet TDT run locally without sending audio to external servers.',
  'Let us schedule the design review for tomorrow morning and include the latency benchmarks for Nemotron Streaming.',
];

export function useVoiceRecorder({
  language,
  modelName,
  onComplete,
  onCancel,
}: UseVoiceRecorderOptions) {
  const [pipelineState, setPipelineState] = useState<PipelineState>('idle');
  const [liveTranscript, setLiveTranscript] = useState('');
  const [audioLevels, setAudioLevels] = useState<number[]>(Array(9).fill(0.15));

  const rafRef = useRef<number | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const analyserRef = useRef<AnalyserNode | null>(null);
  const recognitionRef = useRef<SpeechRecognitionInstanceLike | null>(null);
  const startTsRef = useRef<number>(0);
  const finalTextRef = useRef<string>('');
  const interimTextRef = useRef<string>('');
  const sampleIdxRef = useRef<number>(0);
  const pipelineStateRef = useRef<PipelineState>('idle');

  useEffect(() => {
    pipelineStateRef.current = pipelineState;
  }, [pipelineState]);

  const stopHardware = useCallback(() => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    if (recognitionRef.current) {
      try {
        recognitionRef.current.stop();
      } catch {
        // ignore stop errors
      }
      recognitionRef.current = null;
    }
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((track) => track.stop());
      streamRef.current = null;
    }
    if (audioCtxRef.current) {
      audioCtxRef.current.close().catch(() => undefined);
      audioCtxRef.current = null;
    }
    analyserRef.current = null;
  }, []);

  const startMeterLoop = useCallback(() => {
    const dataArray = new Uint8Array(32);

    const step = (now: number) => {
      if (pipelineStateRef.current !== 'listening') {
        return;
      }

      if (analyserRef.current) {
        analyserRef.current.getByteFrequencyData(dataArray);
        const next: number[] = [];
        for (let i = 0; i < 9; i++) {
          const bin = dataArray[i + 1] ?? 0;
          const normalized = Math.min(1, Math.max(0.12, (bin / 255) * 1.35));
          next.push(normalized);
        }
        setAudioLevels(next);
      } else {
        const sec = now / 1000;
        const next: number[] = [];
        for (let i = 0; i < 9; i++) {
          const env = 1 - Math.abs(i - 4) * 0.12;
          const wave = 0.45 + 0.45 * Math.sin(sec * 7.4 - i * 0.72) * Math.cos(sec * 3.1 + i * 0.45);
          next.push(Math.min(1, Math.max(0.14, wave * env)));
        }
        setAudioLevels(next);
      }

      rafRef.current = requestAnimationFrame(step);
    };

    rafRef.current = requestAnimationFrame(step);
  }, []);

  const start = useCallback(async () => {
    if (pipelineStateRef.current === 'listening') return;

    finalTextRef.current = '';
    interimTextRef.current = '';
    setLiveTranscript('');
    startTsRef.current = performance.now();
    pipelineStateRef.current = 'listening';
    setPipelineState('listening');

    // Attempt real microphone metering
    try {
      if (navigator.mediaDevices && navigator.mediaDevices.getUserMedia) {
        const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
        if (pipelineStateRef.current !== 'listening') {
          stream.getTracks().forEach((t) => t.stop());
          return;
        }
        streamRef.current = stream;
        const ctx = new AudioContext();
        const source = ctx.createMediaStreamSource(stream);
        const analyser = ctx.createAnalyser();
        analyser.fftSize = 64;
        analyser.smoothingTimeConstant = 0.72;
        source.connect(analyser);
        audioCtxRef.current = ctx;
        analyserRef.current = analyser;
      }
    } catch {
      // Fallback smoothly to harmonic wave animation when mic permission is unavailable
    }

    // Attempt browser SpeechRecognition for live transcript capture in preview
    const win = window as unknown as {
      SpeechRecognition?: new () => SpeechRecognitionInstanceLike;
      webkitSpeechRecognition?: new () => SpeechRecognitionInstanceLike;
    };
    const SpeechRec = win.SpeechRecognition || win.webkitSpeechRecognition;
    if (SpeechRec) {
      try {
        const rec = new SpeechRec();
        rec.continuous = true;
        rec.interimResults = true;
        rec.lang = toBcp47(normalizeLanguageCode(language) ?? 'en');
        rec.onresult = (event) => {
          let finalPart = '';
          let interimPart = '';
          for (let i = 0; i < event.results.length; i++) {
            const res = event.results[i];
            const transcript = res[0]?.transcript ?? '';
            if (res.isFinal) {
              finalPart += `${transcript} `;
            } else {
              interimPart += transcript;
            }
          }
          finalTextRef.current = finalPart.trim();
          interimTextRef.current = interimPart.trim();
          const combined = [finalTextRef.current, interimTextRef.current].filter(Boolean).join(' ');
          setLiveTranscript(combined);
        };
        rec.onerror = () => {
          // Ignore speech recognition errors gracefully
        };
        rec.start();
        recognitionRef.current = rec;
      } catch {
        // Fallback when speech recognition cannot start
      }
    }

    startMeterLoop();
  }, [language, startMeterLoop]);

  const stop = useCallback(() => {
    if (pipelineStateRef.current !== 'listening') return;

    const elapsedSec = Math.max(0.6, (performance.now() - startTsRef.current) / 1000);
    stopHardware();
    pipelineStateRef.current = 'transcribing';
    setPipelineState('transcribing');
    setAudioLevels(Array(9).fill(0.25));

    const captured = [finalTextRef.current, interimTextRef.current].filter(Boolean).join(' ').trim();

    window.setTimeout(() => {
      const outputText =
        captured.length > 0
          ? captured
          : `${SAMPLE_CAPTURED_LINES[sampleIdxRef.current % SAMPLE_CAPTURED_LINES.length]} (Captured via ${modelName})`;
      sampleIdxRef.current += 1;

      pipelineStateRef.current = 'ready';
      setPipelineState('ready');
      setLiveTranscript('');
      onComplete(outputText, Number(elapsedSec.toFixed(1)));

      window.setTimeout(() => {
        if (pipelineStateRef.current === 'ready') {
          pipelineStateRef.current = 'idle';
          setPipelineState('idle');
          setAudioLevels(Array(9).fill(0.15));
        }
      }, 950);
    }, 520);
  }, [modelName, onComplete, stopHardware]);

  const cancel = useCallback(() => {
    stopHardware();
    finalTextRef.current = '';
    interimTextRef.current = '';
    setLiveTranscript('');
    pipelineStateRef.current = 'idle';
    setPipelineState('idle');
    setAudioLevels(Array(9).fill(0.15));
    onCancel?.();
  }, [onCancel, stopHardware]);

  useEffect(() => {
    return () => {
      stopHardware();
    };
  }, [stopHardware]);

  return {
    pipelineState,
    liveTranscript,
    audioLevels,
    start,
    stop,
    cancel,
  };
}
