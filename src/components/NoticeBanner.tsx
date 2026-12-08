import React from 'react';
import { AlertCircle, AlertTriangle, X } from 'lucide-react';
import { useVoca } from '../store/VocaContext';

export const NoticeBanner: React.FC = () => {
  const { notices, dismissNotice, setActiveNav } = useVoca();

  if (notices.length === 0) return null;

  return (
    <div className="flex flex-col gap-2 mb-5" role="region" aria-label="System notices">
      {notices.map((notice) => {
        const isError = notice.level === 'error';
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
            <div className="flex items-center gap-2.5 min-w-0">
              {isError ? (
                <AlertCircle size={15} className="shrink-0" />
              ) : (
                <AlertTriangle size={15} className="shrink-0" style={{ color: 'var(--voca-teal-text)' }} />
              )}
              <span className="font-medium leading-relaxed">{notice.message}</span>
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
