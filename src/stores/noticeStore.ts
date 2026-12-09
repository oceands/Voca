import { create } from 'zustand';
import { bridge, isTauriRuntime } from '../lib/bridge';
import type { AppNotice, NoticeCode, NoticeSource } from '../types/voca';

interface NoticeStoreState {
  notices: AppNotice[];
  hydrateNotices: () => Promise<void>;
  setNotices: (notices: AppNotice[]) => void;
  dismissNotice: (source: NoticeSource, code: NoticeCode) => void;
}

export const useNoticeStore = create<NoticeStoreState>((set) => ({
  notices: [],

  hydrateNotices: async () => {
    if (!isTauriRuntime()) return;
    const notices = await bridge.getNotices();
    set({ notices });
  },

  setNotices: (notices) => set({ notices }),

  dismissNotice: (source, code) => {
    set((state) => ({
      notices: state.notices.filter((n) => !(n.source === source && n.code === code)),
    }));
    bridge.dismissNotice(source, code).catch(() => undefined);
  },
}));
