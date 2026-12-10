import { bridge } from './bridge';
import type { SshConnectOptions, SshEvent } from './types';

export type SshStatus = 'idle' | 'connecting' | 'connected' | 'closed' | 'error';

export interface SshOutputChunk {
  seq: number;
  data: string;
}

export interface SshSessionState {
  id: string | null;
  status: SshStatus;
  error: string;
  host: string;
  port: number;
  username: string;
  output: SshOutputChunk[];
  outputBytes: number;
  nextSeq: number;
}

type Listener = (state: SshSessionState) => void;

// Keep terminal output bounded; the SSH page can be left and re-entered, and
// the session must survive that without growing memory forever.
const MAX_OUTPUT_BYTES = 2 * 1024 * 1024;

const listeners = new Set<Listener>();
let listening = false;
let state: SshSessionState = {
  id: null,
  status: 'idle',
  error: '',
  host: '',
  port: 22,
  username: '',
  output: [],
  outputBytes: 0,
  nextSeq: 0,
};

function emit() {
  for (const listener of listeners) listener(state);
}

function pushOutput(data: string) {
  const chunks = [...state.output, { seq: state.nextSeq, data }];
  let bytes = state.outputBytes + data.length;
  while (chunks.length > 1 && bytes > MAX_OUTPUT_BYTES) {
    const removed = chunks.shift();
    if (!removed) break;
    bytes -= removed.data.length;
  }
  state = {
    ...state,
    output: chunks,
    outputBytes: bytes,
    nextSeq: state.nextSeq + 1,
  };
}

function ensureListener() {
  if (listening) return;
  listening = true;
  bridge.onSsh((event: SshEvent) => {
    if (!state.id || event.id !== state.id) return;
    if (event.kind === 'data' && event.data) {
      pushOutput(event.data);
      emit();
    } else if (event.kind === 'closed') {
      pushOutput('\r\n\x1b[38;5;244m[SSH 会话已关闭]\x1b[0m\r\n');
      state = { ...state, status: 'closed' };
      emit();
    } else if (event.kind === 'error') {
      state = {
        ...state,
        status: 'error',
        error: event.message ?? 'SSH 错误',
      };
      emit();
    }
  });
}

export function getSshState(): SshSessionState {
  return state;
}

export function subscribeSsh(listener: Listener): () => void {
  ensureListener();
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export async function connectSsh(opts: SshConnectOptions): Promise<string> {
  ensureListener();
  state = {
    id: null,
    status: 'connecting',
    error: '',
    host: opts.host,
    port: opts.port,
    username: opts.username,
    output: [],
    outputBytes: 0,
    nextSeq: 0,
  };
  emit();
  try {
    const id = await bridge.sshConnect(opts);
    state = { ...state, id, status: 'connected' };
    emit();
    return id;
  } catch (err) {
    state = { ...state, id: null, status: 'error', error: String(err) };
    emit();
    throw err;
  }
}

export function writeSsh(data: string) {
  if (!state.id || state.status !== 'connected') return;
  void bridge.sshWrite(state.id, data).catch((err) => {
    state = { ...state, status: 'error', error: String(err) };
    emit();
  });
}

export function disconnectSsh() {
  if (state.id) void bridge.sshDisconnect(state.id);
  state = {
    id: null,
    status: 'idle',
    error: '',
    host: '',
    port: 22,
    username: '',
    output: [],
    outputBytes: 0,
    nextSeq: 0,
  };
  emit();
}
