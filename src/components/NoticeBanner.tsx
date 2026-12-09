import React from 'react';
import { AlertCircle, AlertTriangle, X } from 'lucide-react';
import { formatNotice } from '../lib/notices';
import { useNoticeStore } from '../stores/noticeStore';
import { useSettingsStore } from '../stores/settingsStore';

export const NoticeBanner: React.FC = () => {
  const notices = useNoticeStore((s) => s.notices);
  const dismissNotice = useNoticeStore((s) => s.dismissNotice);
  const setActiveNav = useSettingsStore((s) => s.setActiveNav);

  if (notices.length === 0) return null;

  return (
    <div className="flex flex-col gap-2 mb-5" role="region" aria-label="System notices">
      {notices.map((notice) => {
        const isError = notice.level === 'error';
        const copy = formatNotice(notice);
        return (
          <div
            key={notice.source}
            role="alert"
            className="px-4 py-3 rounded-xl flex items-center justify-between gap-3 text-xs"
            style={{
              backgroundColor: isError ? 'var(--voca-rose-soft)' : 'var(--voca-surface)',
              color: isError ? 'var(--voca-rose-text)' : 'var(--voca-text)',
              border: isError
                ? '1px solid var(--voca-rose)'
                : '1px solid var(--voca-border-strong)',
            }}
          >
            <div className="flex items-start gap-2.5 min-w-0">
              {isError ? (
                <AlertCircle size={15} className="shrink-0 mt-0.5" />
              ) : (
                <AlertTriangle
                  size={15}
                  className="shrink-0 mt-0.5"
                  style={{ color: 'var(--voca-teal-text)' }}
                />
              )}
              <div className="min-w-0">
                <div className="font-semibold">{copy.title}</div>
                <div className="opacity-90 leading-relaxed">{copy.description}</div>
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              {notice.code === 'modelMissing' && (
                <button
                  type="button"
                  onClick={() => setActiveNav('models')}
                  className="px-2.5 py-1 rounded-lg font-semibold cursor-pointer"
                  style={{
                    backgroundColor: 'var(--voca-surface)',
                    color: 'var(--voca-text)',
                    border: '1px solid var(--voca-border-strong)',
                  }}
                >
                  Open Models
                </button>
              )}
              <button
                type="button"
                onClick={() => dismissNotice(notice.source, notice.code)}
                aria-label="Dismiss notice"
                className="p-1 rounded-lg cursor-pointer opacity-80 hover:opacity-100"
              >
                <X size={14} />
              </button>
            </div>
          </div>
        );
      })}
    </div>
  );
};
