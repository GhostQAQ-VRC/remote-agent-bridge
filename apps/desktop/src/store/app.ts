import { create } from 'zustand';
import { bridge } from '../lib/bridge';
import type { AppEvent, AppSnapshot, Settings, UpdateInfo } from '../lib/types';

export type Page = 'home' | 'devices' | 'history' | 'ssh' | 'ai' | 'settings';
export type SettingsSection = 'appearance' | 'streaming' | 'security' | 'network' | 'about';

export interface ToastItem {
  id: number;
  tone: 'info' | 'ok' | 'warn' | 'error';
  message: string;
}

type HostAuthRequest = Extract<AppEvent, { type: 'host-auth' }>['request'];
type PasswordPrompt = Extract<AppEvent, { type: 'password-required' }>;
type SasPrompt = Extract<AppEvent, { type: 'sas' }>;

interface AppStore {
  snapshot: AppSnapshot | null;
  page: Page;
  settingsSection: SettingsSection;
  booted: boolean;
  toasts: ToastItem[];
  hostAuth: HostAuthRequest | null;
  passwordPrompt: PasswordPrompt | null;
  sasPrompt: SasPrompt | null;
  connectingTarget: string | null;
  updateInfo: UpdateInfo | null;
  updateChecking: boolean;
  init: () => Promise<void>;
  checkUpdate: (silent?: boolean) => Promise<void>;
  setPage: (page: Page) => void;
  setSettingsSection: (s: SettingsSection) => void;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  pushToast: (tone: ToastItem['tone'], message: string) => void;
  dismissToast: (id: number) => void;
  clearHostAuth: () => void;
  clearPasswordPrompt: () => void;
  clearSasPrompt: () => void;
  setConnectingTarget: (t: string | null) => void;
}

let toastSeq = 1;
// Settings writes are read-modify-write on the backend; serialise them so two
// concurrent updates cannot overwrite each other's fields.
let settingsQueue: Promise<void> = Promise.resolve();

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return !!v && typeof v === 'object' && !Array.isArray(v);
}

function deepMerge<T>(base: T, patch: unknown): T {
  if (!isPlainObject(patch)) return patch as T;
  const out: Record<string, unknown> = { ...(base as object) };
  for (const [k, v] of Object.entries(patch)) {
    const b = (base as Record<string, unknown>)[k];
    out[k] = isPlainObject(v) && isPlainObject(b) ? deepMerge(b, v) : v;
  }
  return out as T;
}

const initialPage = (() => {
  const p = new URLSearchParams(window.location.search).get('page');
  return p === 'devices' || p === 'history' || p === 'ssh' || p === 'ai' || p === 'settings' ? (p as Page) : 'home';
})();

const initialSection = (() => {
  const s = new URLSearchParams(window.location.search).get('section');
  return s === 'streaming' || s === 'security' || s === 'network' || s === 'about' ? (s as SettingsSection) : 'appearance';
})();

export const useApp = create<AppStore>((set, get) => ({
  snapshot: null,
  page: initialPage,
  settingsSection: initialSection,
  booted: false,
  toasts: [],
  hostAuth: null,
  passwordPrompt: null,
  sasPrompt: null,
  connectingTarget: null,
  updateInfo: null,
  updateChecking: false,

  init: async () => {
    if (get().booted) return;
    bridge.onState((snapshot) => {
      set({ snapshot });
      const s = snapshot.session;
      if (!s || s.phase === 'connected') {
        set({ passwordPrompt: null, sasPrompt: null });
      }
    });
    bridge.onEvent((event) => {
      switch (event.type) {
        case 'host-auth':
          set({ hostAuth: event.request });
          break;
        case 'password-required':
          set({ passwordPrompt: event });
          break;
        case 'sas':
          set({ sasPrompt: event });
          break;
        case 'toast':
          get().pushToast(event.tone, event.message);
          break;
        case 'ended': {
          // A reconnect (e.g. "request control") can start a new session before the
          // previous task emits its final event. Don't let the stale event wipe
          // the new session's password prompt or show a misleading toast.
          const current = get().snapshot?.session;
          if (!current || current.phase === 'ended') {
            set({ hostAuth: null, passwordPrompt: null, sasPrompt: null });
            if (event.reason) get().pushToast(event.kind === 'error' ? 'error' : 'info', event.reason);
          }
          break;
        }
        default:
          break;
      }
    });
    try {
      const snapshot = await bridge.getState();
      set({ snapshot, booted: true });
    } catch {
      set({ booted: true });
    }
    window.setTimeout(() => void get().checkUpdate(true), 1500);
  },

  setPage: (page) => set({ page }),

  setSettingsSection: (settingsSection) => set({ settingsSection }),

  checkUpdate: async (silent = false) => {
    if (get().updateChecking) return;
    set({ updateChecking: true });
    try {
      const info = await bridge.checkUpdate();
      set({ updateInfo: info, updateChecking: false });
      if (info.available) {
        get().pushToast('info', `发现新版本 v${info.latest}，可在设置 → 关于中查看`);
      } else if (!silent) {
        get().pushToast('ok', '已是最新版本');
      }
    } catch (err) {
      set({ updateChecking: false });
      if (!silent) get().pushToast('warn', `检查更新失败：${String(err)}`);
    }
  },

  updateSettings: (patch) => {
    const run = async () => {
      const current = get().snapshot;
      if (!current) return;
      // Merge against the latest snapshot inside the queue, not the state
      // captured when the caller created the patch.
      const next = deepMerge(current.settings, patch);
      try {
        const snapshot = await bridge.setSettings(next);
        if (snapshot) set({ snapshot });
      } catch (err) {
        get().pushToast('error', String(err));
        // The backend may have saved part of the batch (e.g. autostart
        // failure); resync so the UI reflects the real state.
        try {
          const snapshot = await bridge.getState();
          if (snapshot) set({ snapshot });
        } catch {
          /* ignore resync failure */
        }
      }
    };
    settingsQueue = settingsQueue.then(run, run);
    return settingsQueue;
  },

  pushToast: (tone, message) => {
    const id = toastSeq++;
    set((s) => ({ toasts: [...s.toasts.slice(-2), { id, tone, message }] }));
    window.setTimeout(() => {
      get().dismissToast(id);
    }, 3200);
  },

  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
  clearHostAuth: () => set({ hostAuth: null }),
  clearPasswordPrompt: () => set({ passwordPrompt: null }),
  clearSasPrompt: () => set({ sasPrompt: null }),
  setConnectingTarget: (t) => set({ connectingTarget: t }),
}));
