import type { AppNotice, NoticeCode } from '../types/voca';

export interface NoticeCopy {
  title: string;
  description: string;
}

export const NOTICE_COPY: Record<NoticeCode, NoticeCopy> = {
  microphoneSilent: {
    title: 'Microphone captured digital silence',
    description:
      'Your selected input device produced zero audio signal. Check your microphone connection or hardware mute switch.',
  },
  microphoneUnavailable: {
    title: 'Microphone unavailable',
    description:
      'Voca could not open your audio input device. Verify your microphone in Advanced settings.',
  },
  micPermissionDenied: {
    title: 'Microphone permission required',
    description:
      'Allow microphone access in your operating system privacy settings to capture speech locally.',
  },
  modelMissing: {
    title: 'Selected speech model is not downloaded',
    description:
      'Download the active model in the Models tab (or switch to an installed model) before dictating.',
  },
  modelLoadFailed: {
    title: 'Failed to load speech model',
    description:
      'The selected GGUF model could not be initialized. Try switching to CPU mode or re-downloading the model.',
  },
  transcriptionFailed: {
    title: 'Transcription failed',
    description:
      'Your audio clip was saved safely in Home history so you can retry transcription anytime.',
  },
  pasteBlockedByAdmin: {
    title: 'Saved in History (elevated target app)',
    description:
      'The active window is running with elevated administrator privileges, so Voca could not paste automatically. Your transcript is saved in History.',
  },
  pasteFallbackClipboard: {
    title: 'Copied to clipboard instead of pasting',
    description:
      'Automatic text insertion could not complete. Your transcript is ready to paste manually and saved in History.',
  },
  shortcutRegistrationFailed: {
    title: 'Global shortcut listener unavailable',
    description:
      'Check OS Accessibility permissions or choose a different shortcut in General settings. You can still dictate from the Home button.',
  },
  permissionRequired: {
    title: 'System permissions required',
    description:
      'Grant Accessibility and Microphone permissions so Voca can listen for global shortcuts and capture audio.',
  },
  settingsRecovered: {
    title: 'Recovered corrupted settings',
    description:
      'Some malformed entries in settings.json were reset to safe defaults while preserving valid preferences.',
  },
  downloadFailed: {
    title: 'Model download interrupted',
    description:
      'Partial download progress has been kept on disk. Click Resume in Models to continue.',
  },
  polishFallback: {
    title: 'AI Polish unavailable — pasted standard transcript',
    description:
      'Your configured LLM endpoint returned an error or timed out, so Voca fell back cleanly to local Dictionary cleanup.',
  },
  engineCrash: {
    title: 'Speech worker restarted',
    description:
      'The isolated transcription worker exited unexpectedly. Your recording is saved in History for retry.',
  },
};

export function formatNotice(notice: AppNotice): { title: string; description: string } {
  const copy = NOTICE_COPY[notice.code] ?? {
    title: 'System notice',
    description: 'Check Voca settings or logs for more details.',
  };
  const detail = notice.detail?.trim();
  if (!detail) {
    return copy;
  }
  return {
    title: copy.title,
    description: `${copy.description} (${detail})`,
  };
}
