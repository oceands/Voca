import { describe, expect, it } from 'vitest';
import { formatNotice, NOTICE_COPY } from './notices';
import type { AppNotice, NoticeCode } from '../types/voca';

const ALL_CODES: NoticeCode[] = [
  'microphoneSilent',
  'microphoneUnavailable',
  'micPermissionDenied',
  'modelMissing',
  'modelLoadFailed',
  'transcriptionFailed',
  'pasteBlockedByAdmin',
  'pasteFallbackClipboard',
  'shortcutRegistrationFailed',
  'permissionRequired',
  'settingsRecovered',
  'downloadFailed',
  'polishFallback',
  'engineCrash',
];

describe('notices', () => {
  it('defines non-empty copy for every NoticeCode variant', () => {
    expect(Object.keys(NOTICE_COPY).sort()).toEqual([...ALL_CODES].sort());
    for (const code of ALL_CODES) {
      const entry = NOTICE_COPY[code];
      expect(entry.title.trim().length).toBeGreaterThan(0);
      expect(entry.description.trim().length).toBeGreaterThan(0);
    }
  });

  it('formats notices with and without detail cleanly', () => {
    const base: AppNotice = {
      code: 'pasteBlockedByAdmin',
      level: 'warning',
      source: 'dictation',
      detail: null,
      createdAt: new Date().toISOString(),
    };
    const withoutDetail = formatNotice(base);
    expect(withoutDetail.title).toContain('History');
    expect(withoutDetail.description).not.toContain('()');

    const withDetail = formatNotice({ ...base, detail: 'TaskMgr.exe' });
    expect(withDetail.description).toContain('TaskMgr.exe');
  });
});
