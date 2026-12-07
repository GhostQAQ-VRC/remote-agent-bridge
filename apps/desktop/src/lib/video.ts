import { useEffect, useRef, useState } from 'react';
import { bridge, isDesktop } from './bridge';

export interface VideoState {
  status: 'idle' | 'connecting' | 'live' | 'error' | 'unsupported';
  width: number;
  height: number;
  error?: string;
}

function hex2(n: number): string {
  return n.toString(16).padStart(2, '0').toUpperCase();
}

/* ----------------------------- H.264 SPS parsing ----------------------------- */

interface NalUnit {
  type: number;
  body: Uint8Array;
}

function findNalUnits(data: Uint8Array, wanted: number): NalUnit[] {
  const units: NalUnit[] = [];
  let i = 0;
  while (i + 3 < data.length) {
    if (data[i] === 0 && data[i + 1] === 0) {
      const scLen = data[i + 2] === 1 ? 3 : data[i + 2] === 0 && data[i + 3] === 1 ? 4 : 0;
      if (!scLen) {
        i++;
        continue;
      }
      const header = i + scLen;
      if (header >= data.length) break;
      const type = data[header] & 0x1f;
      let end = data.length;
      for (let j = header + 1; j + 3 < data.length; j++) {
        if (
          data[j] === 0 &&
          data[j + 1] === 0 &&
          (data[j + 2] === 1 || (data[j + 2] === 0 && data[j + 3] === 1))
        ) {
          end = j;
          break;
        }
      }
      if (type === wanted) {
        units.push({ type, body: data.subarray(header + 1, end) });
      }
      i = end;
    } else {
      i++;
    }
  }
  return units;
}

function unescapeRbsp(data: Uint8Array): Uint8Array {
  const out = new Uint8Array(data.length);
  let len = 0;
  let zeros = 0;
  for (let i = 0; i < data.length; i++) {
    const byte = data[i];
    if (zeros >= 2 && byte === 0x03) {
      zeros = 0;
      continue;
    }
    out[len++] = byte;
    zeros = byte === 0 ? zeros + 1 : 0;
  }
  return out.subarray(0, len);
}

class BitReader {
  private data: Uint8Array;
  private pos = 0;

  constructor(data: Uint8Array) {
    this.data = data;
  }

  read(bits: number): number {
    let value = 0;
    for (let i = 0; i < bits; i++) {
      const byte = this.data[this.pos >> 3] ?? 0;
      const bit = (byte >> (7 - (this.pos & 7))) & 1;
      this.pos++;
      value = (value << 1) | bit;
    }
    return value;
  }

  ue(): number {
    let zeros = 0;
    while (this.pos < this.data.length * 8 && this.read(1) === 0) {
      zeros++;
      if (zeros > 31) return 0;
    }
    if (zeros === 0) return 0;
    return 2 ** zeros - 1 + this.read(zeros);
  }

  se(): number {
    const v = this.ue();
    return v & 1 ? (v + 1) / 2 : -(v / 2);
  }
}

function skipScalingList(br: BitReader, size: number) {
  let last = 8;
  let next = 8;
  for (let i = 0; i < size; i++) {
    if (next !== 0) {
      const delta = br.se();
      next = (last + delta + 256) % 256;
    }
    last = next === 0 ? last : next;
  }
}

function parseSps(payload: Uint8Array): { width: number; height: number; codec: string } | null {
  let sps: NalUnit | undefined;
  try {
    sps = findNalUnits(payload, 7)[0];
  } catch {
    return null;
  }
  if (!sps) return null;
  try {
    const br = new BitReader(unescapeRbsp(sps.body));
    const profile = br.read(8);
    const compat = br.read(8);
    const level = br.read(8);
    br.ue(); // seq_parameter_set_id
    if ([100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134, 135].includes(profile)) {
      const chroma = br.ue();
      if (chroma === 3) br.read(1);
      br.ue(); // bit_depth_luma_minus8
      br.ue(); // bit_depth_chroma_minus8
      br.read(1); // qpprime
      if (br.read(1)) {
        const count = chroma !== 3 ? 8 : 12;
        for (let i = 0; i < count; i++) {
          if (br.read(1)) skipScalingList(br, i < 6 ? 16 : 64);
        }
      }
    }
    br.ue(); // log2_max_frame_num_minus4
    const pocType = br.ue();
    if (pocType === 0) {
      br.ue();
    } else if (pocType === 1) {
      br.read(1);
      br.se();
      br.se();
      const n = br.ue();
      for (let i = 0; i < n; i++) br.se();
    }
    br.ue(); // max_num_ref_frames
    br.read(1); // gaps_in_frame_num
    const widthMbs = br.ue() + 1;
    const heightMap = br.ue() + 1;
    const frameMbsOnly = br.read(1);
    if (!frameMbsOnly) br.read(1);
    br.read(1); // direct_8x8
    let cropL = 0;
    let cropR = 0;
    let cropT = 0;
    let cropB = 0;
    if (br.read(1)) {
      cropL = br.ue();
      cropR = br.ue();
      cropT = br.ue();
      cropB = br.ue();
    }
    const width = widthMbs * 16 - (cropL + cropR) * 2;
    const height = (2 - frameMbsOnly) * heightMap * 16 - (cropT + cropB) * 2 * (2 - frameMbsOnly);
    if (!width || !height || width > 8192 || height > 8192) return null;
    return {
      width,
      height,
      codec: `avc1.${hex2(profile)}${hex2(compat)}${hex2(level)}`,
    };
  } catch {
    return null;
  }
}


/* ----------------------------- H.265 helpers ----------------------------- */

/** Return full NAL units (including the 2-byte HEVC header). */
function hevcNalUnits(data: Uint8Array): Uint8Array[] {
  const units: Uint8Array[] = [];
  let i = 0;
  let start = -1;
  const isStart = (j: number) =>
    j + 3 < data.length &&
    data[j] === 0 &&
    data[j + 1] === 0 &&
    (data[j + 2] === 1 || (data[j + 2] === 0 && data[j + 3] === 1));
  while (i + 3 < data.length) {
    if (isStart(i)) {
      const sc = data[i + 2] === 1 ? 3 : 4;
      if (start >= 0) units.push(data.slice(start, i));
      start = i + sc;
      i += sc;
    } else {
      i++;
    }
  }
  if (start >= 0) units.push(data.slice(start));
  return units;
}

function hevcNalType(nal: Uint8Array): number {
  return nal.length ? (nal[0] >> 1) & 0x3f : -1;
}

function buildHevcDescription(vps: Uint8Array, sps: Uint8Array, pps: Uint8Array, level: number) {
  const out: number[] = [
    1, 0x01, 0x60, 0, 0, 0, 0x90, 0, 0, 0, 0, 0, level,
    0xf0, 0, 0xfc, 0xfd, 0xf8, 0xf8, 0, 0, 0x0f, 3,
  ];
  for (const nal of [vps, sps, pps]) {
    out.push(0x80 | hevcNalType(nal), 0, 1, (nal.length >> 8) & 255, nal.length & 255, ...nal);
  }
  return new Uint8Array(out);
}

function parseHevcParams(payload: Uint8Array): {
  codec: string;
  description: Uint8Array;
} | null {
  const units = hevcNalUnits(payload);
  const vps = units.find((nal) => hevcNalType(nal) === 32);
  const sps = units.find((nal) => hevcNalType(nal) === 33);
  const pps = units.find((nal) => hevcNalType(nal) === 34);
  if (!vps || !sps || !pps) return null;
  const level = sps.length > 14 ? sps[14] : 93;
  return {
    codec: `hvc1.1.6.L${level}.B0`,
    description: buildHevcDescription(vps, sps, pps, level),
  };
}

/** WebCodecs expects length-prefixed NALs when a description is supplied. */
function hevcChunkData(payload: Uint8Array): Uint8Array {
  const units = hevcNalUnits(payload).filter((nal) => {
    const type = hevcNalType(nal);
    return type < 32 || type === 39 || type === 40;
  });
  let size = 0;
  for (const nal of units) size += 4 + nal.length;
  const out = new Uint8Array(size);
  const view = new DataView(out.buffer);
  let offset = 0;
  for (const nal of units) {
    view.setUint32(offset, nal.length);
    offset += 4;
    out.set(nal, offset);
    offset += nal.length;
  }
  return out;
}

/* ----------------------------- video stream hook ----------------------------- */


/**
 * Receives Annex-B H.264 frames from the local media bridge (WebSocket),
 * decodes with WebCodecs and paints the newest frame to a canvas. The decoder
 * is reconfigured when the SPS announces a new resolution (display switch).
 */
export function useVideoStream(
  canvasRef: React.RefObject<HTMLCanvasElement | null>,
  active: boolean,
): VideoState {
  const [state, setState] = useState<VideoState>({
    status: 'idle',
    width: 0,
    height: 0,
  });
  const decoderRef = useRef<VideoDecoder | null>(null);

  useEffect(() => {
    if (!active || !isDesktop) {
      setState({ status: 'idle', width: 0, height: 0 });
      return;
    }

    if (typeof window === 'undefined' || !('VideoDecoder' in window)) {
      setState({
        status: 'unsupported',
        width: 0,
        height: 0,
        error: '当前 WebView 不支持 WebCodecs，无法解码远程画面。',
      });
      return;
    }

    let disposed = false;
    let ws: WebSocket | null = null;
    let decoder: VideoDecoder | null = null;
    let decoderWidth = 0;
    let decoderHeight = 0;
    let configWidth = 0;
    let configHeight = 0;
    let retries = 0;
    let firstFrame = true;

    setState({ status: 'connecting', width: 0, height: 0 });

    const canvas = canvasRef.current;
    const ctx = canvas?.getContext('2d', { alpha: false, desynchronized: true }) ?? null;

    const paint = (frame: VideoFrame) => {
      try {
        if (!canvas || !ctx) return;
        if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
          canvas.width = frame.displayWidth;
          canvas.height = frame.displayHeight;
        }
        ctx.drawImage(frame, 0, 0, canvas.width, canvas.height);
        if (firstFrame) {
          firstFrame = false;
          setState((s) => ({ ...s, status: 'live', width: frame.displayWidth, height: frame.displayHeight }));
        }
      } finally {
        frame.close();
      }
    };

    const makeDecoder = (
      codec: string,
      width: number,
      height: number,
      description?: Uint8Array,
    ) => {
      try {
        decoder?.close();
      } catch {
        /* ignore */
      }
      const dec = new VideoDecoder({
        output: paint,
        error: (e) => {
          if (!disposed) {
            setState((s) => ({ ...s, status: 'error', error: String(e?.message ?? e) }));
          }
        },
      });
      const config: VideoDecoderConfig = {
        codec,
        codedWidth: width || undefined,
        codedHeight: height || undefined,
        optimizeForLatency: true,
        hardwareAcceleration: 'no-preference',
      };
      if (description) {
        config.description = description;
      } else {
        (config as unknown as Record<string, unknown>).avc = { format: 'annexb' };
      }
      dec.configure(config);
      decoder = dec;
      decoderRef.current = dec;
      decoderWidth = width;
      decoderHeight = height;
      if (width && height) {
        setState((s) => ({ ...s, width, height, status: s.status === 'live' ? 'live' : 'connecting' }));
      }
    };

    const handleBinary = (data: ArrayBuffer) => {
      if (data.byteLength < 16) return;
      const view = new DataView(data);
      const codecId = view.getUint8(0);
      const flags = view.getUint8(1);
      const pts = view.getUint32(4, false);
      const len = view.getUint32(8, false);
      if (len + 16 > data.byteLength) return;
      const payload = new Uint8Array(data, 16, len);
      const key = (flags & 1) !== 0;
      if (codecId !== 3 && codecId !== 4) return;
      const isHevc = codecId === 4;
      let chunkData: Uint8Array = payload;

      if (isHevc) {
        const params = parseHevcParams(payload);
        chunkData = hevcChunkData(payload);
        if (!decoder) {
          if (!key || !params) return;
          try {
            makeDecoder(params.codec, configWidth, configHeight, params.description);
          } catch (e) {
            setState({ status: 'error', width: 0, height: 0, error: `H.265 解码器初始化失败：${String(e)}` });
            return;
          }
        } else if (key && params) {
          const width = configWidth || decoderWidth;
          const height = configHeight || decoderHeight;
          if (width !== decoderWidth || height !== decoderHeight) {
            try {
              makeDecoder(params.codec, width, height, params.description);
              firstFrame = true;
            } catch (e) {
              setState((s) => ({ ...s, status: 'error', error: `H.265 分辨率切换失败：${String(e)}` }));
              return;
            }
          }
        }
      } else {
        if (!decoder) {
          if (!key) return;
          const info = parseSps(payload);
          try {
            if (info) makeDecoder(info.codec, info.width, info.height);
            else makeDecoder('avc1.42E01E', configWidth, configHeight);
          } catch (e) {
            setState({ status: 'error', width: 0, height: 0, error: `解码器初始化失败：${String(e)}` });
            return;
          }
        } else if (key) {
          const info = parseSps(payload);
          if (info && (info.width !== decoderWidth || info.height !== decoderHeight)) {
            try {
              makeDecoder(info.codec, info.width, info.height);
              firstFrame = true;
            } catch (e) {
              setState((s) => ({ ...s, status: 'error', error: `分辨率切换失败：${String(e)}` }));
              return;
            }
          }
        }
      }
      if (!decoder) return;
      try {
        decoder.decode(
          new EncodedVideoChunk({
            type: key ? 'key' : 'delta',
            timestamp: pts * 1000,
            data: chunkData,
          }),
        );
      } catch {
        /* decoder may be closing; ignore */
      }
    };

    const connect = async () => {
      try {
        const info = await bridge.getVideoBridge();
        if (disposed) return;
        if (!info) {
          setState({ status: 'error', width: 0, height: 0, error: '媒体通道尚未就绪' });
          return;
        }
        const url = `${info.url}${info.url.includes('?') ? '&' : '?'}token=${encodeURIComponent(info.token)}`;
        ws = new WebSocket(url);
        ws.binaryType = 'arraybuffer';
        ws.onopen = () => {
          retries = 0;
        };
        ws.onmessage = (ev) => {
          if (typeof ev.data === 'string') {
            try {
              const msg = JSON.parse(ev.data);
              if (msg.type === 'video_config') {
                configWidth = Number(msg.width) || 0;
                configHeight = Number(msg.height) || 0;
                if (!decoder) {
                  setState((s) => ({ ...s, width: configWidth, height: configHeight }));
                }
              }
            } catch {
              /* ignore */
            }
          } else if (ev.data instanceof ArrayBuffer) {
            handleBinary(ev.data);
          }
        };
        ws.onclose = () => {
          if (disposed) return;
          retries += 1;
          if (retries <= 5 && active) {
            window.setTimeout(() => {
              if (!disposed) void connect();
            }, 700);
          } else {
            setState((s) => ({ ...s, status: 'error', error: '媒体通道已断开' }));
          }
        };
        ws.onerror = () => {
          /* onclose handles retry */
        };
      } catch (e) {
        if (!disposed) setState({ status: 'error', width: 0, height: 0, error: String(e) });
      }
    };

    void connect();

    return () => {
      disposed = true;
      ws?.close();
      ws = null;
      try {
        decoder?.close();
      } catch {
        /* ignore */
      }
      decoder = null;
      decoderRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [active]);

  return state;
}
