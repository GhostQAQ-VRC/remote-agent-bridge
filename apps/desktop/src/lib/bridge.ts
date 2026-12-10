import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AppEvent,
  AppSnapshot,
  CodecCaps,
  ConnectOptions,
  KeyInput,
  PointerBatch,
  SessionState,
  Settings,
  SshConnectOptions,
  SshEvent,
  UnderlayDiag,
  UpdateInfo,
} from './types';
import { mockBridge } from './mock';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export interface Bridge {
  kind: 'tauri' | 'mock';
  getState(): Promise<AppSnapshot>;
  onState(cb: (s: AppSnapshot) => void): () => void;
  onEvent(cb: (e: AppEvent) => void): () => void;
  setSettings(settings: Settings): Promise<AppSnapshot>;
  setDeviceName(name: string): Promise<void>;
  setPassword(password: string): Promise<void>;
  clearPassword(): Promise<void>;
  finishSetup(name: string, password?: string): Promise<void>;
  startHost(): Promise<void>;
  stopHost(): Promise<void>;
  connect(target: string, opts: ConnectOptions): Promise<void>;
  cancelConnect(): Promise<void>;
  disconnect(): Promise<void>;
  submitPassword(password: string, remember: boolean): Promise<void>;
  respondHostAuth(
    requestId: string,
    approve: boolean,
    permission: 'control' | 'view',
  ): Promise<void>;
  sendPointer(e: PointerBatch): void;
  readClipboard(): Promise<string>;
  sendKey(e: KeyInput): void;
  setViewOnly(viewOnly: boolean): Promise<void>;
  requestControl(): Promise<void>;
  setClipboardSync(enabled: boolean): Promise<void>;
  selectDisplay(displayId: number): Promise<void>;
  setQuality(quality: string): Promise<void>;
  getVideoBridge(): Promise<{ url: string; token: string } | null>;
  getCodecCaps(): Promise<CodecCaps>;
  getEasyTierToml(): Promise<string>;
  getFrpToml(): Promise<string>;
  checkUpdate(): Promise<UpdateInfo>;
  openRelease(url: string): Promise<void>;
  sshConnect(opts: SshConnectOptions): Promise<string>;
  sshWrite(id: string, data: string): Promise<void>;
  sshDisconnect(id: string): Promise<void>;
  onSsh(cb: (e: SshEvent) => void): () => void;
  diagnoseUnderlay(kind: string): Promise<UnderlayDiag>;
  startEasyTierElevated(): Promise<void>;
  addTrusted(code: string, name: string, platform: string): Promise<void>;
  removeTrusted(code: string): Promise<void>;
  shareInfo(): Promise<{ code: string; lan: string[]; port: number }>;
  openLogs(): Promise<void>;
  setFullscreen(fullscreen: boolean): Promise<void>;
  windowControl(action: 'minimize' | 'maximize' | 'close'): void;
}

class TauriBridge implements Bridge {
  kind = 'tauri' as const;

  async getState(): Promise<AppSnapshot> {
    return invoke<AppSnapshot>('get_state');
  }

  onState(cb: (s: AppSnapshot) => void): () => void {
    let un: (() => void) | null = null;
    let disposed = false;
    void listen<AppSnapshot>('md://state', (e) => cb(e.payload)).then((fn) => {
      if (disposed) fn();
      else un = fn;
    });
    return () => {
      disposed = true;
      un?.();
    };
  }

  onEvent(cb: (e: AppEvent) => void): () => void {
    let un: (() => void) | null = null;
    let disposed = false;
    void listen<AppEvent>('md://event', (e) => cb(e.payload)).then((fn) => {
      if (disposed) fn();
      else un = fn;
    });
    return () => {
      disposed = true;
      un?.();
    };
  }

  setSettings(settings: Settings): Promise<AppSnapshot> {
    return invoke<AppSnapshot>('set_settings', { settings });
  }
  setDeviceName(name: string): Promise<void> {
    return invoke('set_device_name', { name });
  }
  setPassword(password: string): Promise<void> {
    return invoke('set_password', { password });
  }
  clearPassword(): Promise<void> {
    return invoke('clear_password');
  }
  finishSetup(name: string, password?: string): Promise<void> {
    return invoke('finish_setup', { name, password: password ?? null });
  }
  startHost(): Promise<void> {
    return invoke('start_host');
  }
  stopHost(): Promise<void> {
    return invoke('stop_host');
  }
  connect(target: string, opts: ConnectOptions): Promise<void> {
    return invoke('connect', {
      target,
      method: opts.method,
      password: opts.password ?? null,
      viewOnly: opts.viewOnly ?? false,
    });
  }
  cancelConnect(): Promise<void> {
    return invoke('cancel_connect');
  }
  disconnect(): Promise<void> {
    return invoke('disconnect');
  }
  submitPassword(password: string, remember: boolean): Promise<void> {
    return invoke('submit_password', { password, remember });
  }
  respondHostAuth(
    requestId: string,
    approve: boolean,
    permission: 'control' | 'view',
  ): Promise<void> {
    return invoke('respond_host_auth', { requestId, approve, permission });
  }
  readClipboard(): Promise<string> {
    return invoke<string>('read_clipboard');
  }
  sendPointer(e: PointerBatch): void {
    void invoke('send_pointer', {
      x: e.x,
      y: e.y,
      displayId: e.displayId,
      buttons: e.buttons,
      wheel: e.wheel,
    });
  }
  sendKey(e: KeyInput): void {
    void invoke('send_key', {
      down: e.down,
      scancode: e.scancode,
      extended: e.extended ?? false,
    });
  }
  setViewOnly(viewOnly: boolean): Promise<void> {
    return invoke('set_view_only', { viewOnly });
  }
  requestControl(): Promise<void> {
    return invoke('request_control');
  }
  setClipboardSync(enabled: boolean): Promise<void> {
    return invoke('set_clipboard_sync', { enabled });
  }
  selectDisplay(displayId: number): Promise<void> {
    return invoke('select_display', { displayId });
  }
  setQuality(quality: string): Promise<void> {
    return invoke('set_quality', { quality });
  }
  getVideoBridge(): Promise<{ url: string; token: string } | null> {
    return invoke('get_video_bridge');
  }
  getCodecCaps(): Promise<CodecCaps> {
    return invoke('get_codec_caps');
  }
  getEasyTierToml(): Promise<string> {
    return invoke('get_easytier_toml');
  }
  getFrpToml(): Promise<string> {
    return invoke('get_frp_toml');
  }
  checkUpdate(): Promise<UpdateInfo> {
    return invoke('check_update');
  }
  openRelease(url: string): Promise<void> {
    return invoke('open_release', { url });
  }
  sshConnect(opts: SshConnectOptions): Promise<string> {
    return invoke('ssh_connect', { ...opts });
  }
  sshWrite(id: string, data: string): Promise<void> {
    return invoke('ssh_write', { id, data });
  }
  sshDisconnect(id: string): Promise<void> {
    return invoke('ssh_disconnect', { id });
  }
  onSsh(cb: (e: SshEvent) => void): () => void {
    const unlisten = listen<SshEvent>('md://ssh', (event) => cb(event.payload));
    return () => {
      void unlisten.then((fn) => fn());
    };
  }
  diagnoseUnderlay(kind: string): Promise<UnderlayDiag> {
    return invoke('diagnose_underlay', { kind });
  }
  startEasyTierElevated(): Promise<void> {
    return invoke('start_easytier_elevated');
  }
  addTrusted(code: string, name: string, platform: string): Promise<void> {
    return invoke('add_trusted', { code, name, platform });
  }
  removeTrusted(code: string): Promise<void> {
    return invoke('remove_trusted', { code });
  }
  shareInfo(): Promise<{ code: string; lan: string[]; port: number }> {
    return invoke('share_info');
  }
  openLogs(): Promise<void> {
    return invoke('open_logs');
  }
  setFullscreen(fullscreen: boolean): Promise<void> {
    return invoke('set_fullscreen', { fullscreen });
  }
  windowControl(action: 'minimize' | 'maximize' | 'close'): void {
    void invoke('window_control', { action });
  }
}

export const bridge: Bridge = (isTauri ? new TauriBridge() : mockBridge) as Bridge;
export const isDesktop = isTauri;
export type { SessionState };
