use crate::error::{Error, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const HEADER_LEN: usize = 8;
pub const MAX_FRAME_LEN: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameType {
    Control = 1,
    Video = 2,
    Audio = 3,
    Cursor = 4,
    Clipboard = 5,
    Ping = 6,
    Pong = 7,
    Bye = 8,
}

impl FrameType {
    pub fn from_u8(value: u8) -> Result<Self> {
        Ok(match value {
            1 => Self::Control,
            2 => Self::Video,
            3 => Self::Audio,
            4 => Self::Cursor,
            5 => Self::Clipboard,
            6 => Self::Ping,
            7 => Self::Pong,
            8 => Self::Bye,
            other => return Err(Error::Frame(format!("unknown frame type {other}"))),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub frame_type: FrameType,
    pub flags: u16,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn new(frame_type: FrameType, flags: u16, payload: Vec<u8>) -> Self {
        Self {
            frame_type,
            flags,
            payload,
        }
    }
}

pub fn encode_frame(frame_type: FrameType, flags: u16, payload: &[u8]) -> Result<Vec<u8>> {
    let total = HEADER_LEN + payload.len();
    if total > MAX_FRAME_LEN {
        return Err(Error::Frame(format!(
            "frame of {total} bytes exceeds {MAX_FRAME_LEN}"
        )));
    }
    let mut out = Vec::with_capacity(total);
    out.push(1); // version
    out.push(frame_type as u8);
    out.extend_from_slice(&flags.to_be_bytes());
    out.extend_from_slice(&(total as u32).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

pub async fn write_frame<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    frame_type: FrameType,
    flags: u16,
    payload: &[u8],
) -> Result<()> {
    let bytes = encode_frame(frame_type, flags, payload)?;
    writer.write_all(&bytes).await?;
    writer.flush().await?;
    Ok(())
}

pub async fn read_frame<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<Frame> {
    let mut header = [0u8; HEADER_LEN];
    reader.read_exact(&mut header).await?;
    if header[0] != 1 {
        return Err(Error::Frame(format!(
            "unsupported frame version {}",
            header[0]
        )));
    }
    let frame_type = FrameType::from_u8(header[1])?;
    let flags = u16::from_be_bytes([header[2], header[3]]);
    let total = u32::from_be_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if !(HEADER_LEN..=MAX_FRAME_LEN).contains(&total) {
        return Err(Error::Frame(format!("invalid frame length {total}")));
    }
    let mut payload = vec![0u8; total - HEADER_LEN];
    reader.read_exact(&mut payload).await?;
    Ok(Frame {
        frame_type,
        flags,
        payload,
    })
}

/// Media frame header (16 bytes, big-endian) prepended to encoded video payloads.
#[derive(Debug, Clone, Copy)]
pub struct MediaHeader {
    pub codec: u8,
    pub flags: u8,
    pub display_id: u16,
    pub pts_ms: u32,
    pub payload_len: u32,
}

pub const MEDIA_HEADER_LEN: usize = 16;
pub const CODEC_H264: u8 = 3;
pub const CODEC_H265: u8 = 4;
pub const MEDIA_FLAG_KEYFRAME: u8 = 0b0000_0001;
pub const MEDIA_FLAG_LAST_CHUNK: u8 = 0b0000_0010;

impl MediaHeader {
    pub fn encode(&self) -> [u8; MEDIA_HEADER_LEN] {
        let mut out = [0u8; MEDIA_HEADER_LEN];
        out[0] = self.codec;
        out[1] = self.flags;
        out[2..4].copy_from_slice(&self.display_id.to_be_bytes());
        out[4..8].copy_from_slice(&self.pts_ms.to_be_bytes());
        out[8..12].copy_from_slice(&self.payload_len.to_be_bytes());
        // 12..16 reserved
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < MEDIA_HEADER_LEN {
            return Err(Error::Frame("media header truncated".into()));
        }
        Ok(Self {
            codec: bytes[0],
            flags: bytes[1],
            display_id: u16::from_be_bytes([bytes[2], bytes[3]]),
            pts_ms: u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            payload_len: u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        })
    }
}

pub fn media_packet(header: MediaHeader, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(MEDIA_HEADER_LEN + payload.len());
    out.extend_from_slice(&header.encode());
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    #[tokio::test]
    async fn roundtrip_control_frame() {
        let (mut a, mut b) = duplex(4096);
        write_frame(&mut a, FrameType::Control, 0, b"hello")
            .await
            .unwrap();
        let frame = read_frame(&mut b).await.unwrap();
        assert_eq!(frame.frame_type, FrameType::Control);
        assert_eq!(frame.payload, b"hello");
    }

    #[tokio::test]
    async fn rejects_oversized_frame_header() {
        let (mut a, mut b) = duplex(64);
        let mut header = [0u8; 8];
        header[0] = 1;
        header[1] = 1;
        header[4..8].copy_from_slice(&(MAX_FRAME_LEN as u32 + 1).to_be_bytes());
        a.write_all(&header).await.unwrap();
        assert!(read_frame(&mut b).await.is_err());
    }

    #[test]
    fn media_header_roundtrip() {
        let h = MediaHeader {
            codec: CODEC_H264,
            flags: MEDIA_FLAG_KEYFRAME,
            display_id: 2,
            pts_ms: 1234,
            payload_len: 99,
        };
        let decoded = MediaHeader::decode(&h.encode()).unwrap();
        assert_eq!(decoded.display_id, 2);
        assert_eq!(decoded.pts_ms, 1234);
        assert_eq!(decoded.flags, 1);
    }
}
