use openh264::encoder::{
    BitRate, Complexity, Encoder, EncoderConfig, FrameType, IntraFramePeriod, Level, Profile,
    RateControlMode, UsageType,
};
use openh264::formats::YUVBuffer;
use openh264::{OpenH264API, Timestamp};
use rayon::prelude::*;

pub mod h264_hw;
pub mod hevc;
pub use hevc::HevcEncoder;

pub const MAX_ENCODE_WIDTH: u32 = 3840;
pub const MAX_ENCODE_HEIGHT: u32 = 2160;

#[derive(Debug, thiserror::Error)]
pub enum CodecError {
    #[error("encoder error: {0}")]
    Encoder(String),
    #[error("invalid dimensions {0}x{1}")]
    Dimensions(u32, u32),
}

#[derive(Debug, Clone)]
pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub keyframe: bool,
    pub width: u32,
    pub height: u32,
    pub pts_ms: u32,
}

/// Convert BGRA (top-down, stride bytes per row) into I420 planes.
/// Chroma uses simple 2x2 box averaging; luminance is BT.709 limited range.
pub fn bgra_to_i420(bgra: &[u8], stride: usize, width: usize, height: usize) -> Vec<u8> {
    let w = width & !1;
    let h = height & !1;
    let y_size = w * h;
    let uv_w = w / 2;
    let uv_h = h / 2;
    let uv_size = uv_w * uv_h;
    let mut out = vec![0u8; y_size + uv_size * 2];
    let (y_plane, uv_planes) = out.split_at_mut(y_size);
    let (u_plane, v_plane) = uv_planes.split_at_mut(uv_size);

    y_plane
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(row, dst)| {
            let src = &bgra[row * stride..row * stride + w * 4];
            for (x, pixel) in dst.iter_mut().enumerate() {
                let b = src[x * 4] as i32;
                let g = src[x * 4 + 1] as i32;
                let r = src[x * 4 + 2] as i32;
                let y = ((47 * r + 157 * g + 16 * b + 128) >> 8) + 16;
                *pixel = y.clamp(0, 255) as u8;
            }
        });

    u_plane
        .par_chunks_mut(uv_w)
        .enumerate()
        .for_each(|(row, dst)| {
            let src_row = &bgra[(row * 2) * stride..];
            let src_row2 = &bgra[(row * 2 + 1) * stride..];
            for (x, pixel) in dst.iter_mut().enumerate() {
                let x0 = x * 2;
                let mut sum_b = 0i32;
                let mut sum_g = 0i32;
                let mut sum_r = 0i32;
                for (src, off) in [
                    (src_row, x0 * 4),
                    (src_row, x0 * 4 + 4),
                    (src_row2, x0 * 4),
                    (src_row2, x0 * 4 + 4),
                ] {
                    sum_b += src[off] as i32;
                    sum_g += src[off + 1] as i32;
                    sum_r += src[off + 2] as i32;
                }
                let b = sum_b / 4;
                let g = sum_g / 4;
                let r = sum_r / 4;
                let u = ((-26 * r - 87 * g + 112 * b + 128) >> 8) + 128;
                *pixel = u.clamp(0, 255) as u8;
            }
        });

    v_plane
        .par_chunks_mut(uv_w)
        .enumerate()
        .for_each(|(row, dst)| {
            let src_row = &bgra[(row * 2) * stride..];
            let src_row2 = &bgra[(row * 2 + 1) * stride..];
            for (x, pixel) in dst.iter_mut().enumerate() {
                let x0 = x * 2;
                let mut sum_b = 0i32;
                let mut sum_g = 0i32;
                let mut sum_r = 0i32;
                for (src, off) in [
                    (src_row, x0 * 4),
                    (src_row, x0 * 4 + 4),
                    (src_row2, x0 * 4),
                    (src_row2, x0 * 4 + 4),
                ] {
                    sum_b += src[off] as i32;
                    sum_g += src[off + 1] as i32;
                    sum_r += src[off + 2] as i32;
                }
                let b = sum_b / 4;
                let g = sum_g / 4;
                let r = sum_r / 4;
                let v = ((112 * r - 102 * g - 10 * b + 128) >> 8) + 128;
                *pixel = v.clamp(0, 255) as u8;
            }
        });

    out
}

/// Convert BGRA (top-down, stride bytes per row) into tightly packed NV12.
/// Luma/chroma use BT.709 limited range, matching the VUI written by the
/// hardware and software encoders.
pub fn bgra_to_nv12(bgra: &[u8], stride: usize, width: usize, height: usize) -> Vec<u8> {
    let w = width & !1;
    let h = height & !1;
    let y_size = w * h;
    let mut out = vec![0u8; y_size + w * (h / 2)];
    let (y_plane, uv_plane) = out.split_at_mut(y_size);

    y_plane
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(row, dst)| {
            let src = &bgra[row * stride..row * stride + w * 4];
            for (x, pixel) in dst.iter_mut().enumerate() {
                let b = src[x * 4] as i32;
                let g = src[x * 4 + 1] as i32;
                let r = src[x * 4 + 2] as i32;
                let y = ((47 * r + 157 * g + 16 * b + 128) >> 8) + 16;
                *pixel = y.clamp(16, 235) as u8;
            }
        });

    uv_plane
        .par_chunks_mut(w)
        .enumerate()
        .for_each(|(row, dst)| {
            let row0 = &bgra[(row * 2) * stride..];
            let row1 = &bgra[(row * 2 + 1) * stride..];
            for x in 0..w / 2 {
                let x0 = x * 2 * 4;
                let mut sum_b = 0i32;
                let mut sum_g = 0i32;
                let mut sum_r = 0i32;
                for (src, off) in [(row0, x0), (row0, x0 + 4), (row1, x0), (row1, x0 + 4)] {
                    sum_b += src[off] as i32;
                    sum_g += src[off + 1] as i32;
                    sum_r += src[off + 2] as i32;
                }
                let b = sum_b / 4;
                let g = sum_g / 4;
                let r = sum_r / 4;
                let u = ((-26 * r - 87 * g + 112 * b + 128) >> 8) + 128;
                let v = ((112 * r - 102 * g - 10 * b + 128) >> 8) + 128;
                dst[x * 2] = u.clamp(16, 240) as u8;
                dst[x * 2 + 1] = v.clamp(16, 240) as u8;
            }
        });
    out
}

pub struct H264Encoder {
    encoder: Encoder,
    width: u32,
    height: u32,
    fps: u32,
    force_keyframe: bool,
}

impl H264Encoder {
    pub fn new(bitrate_bps: u32, fps: u32) -> Result<Self, CodecError> {
        let config = EncoderConfig::new()
            .bitrate(BitRate::from_bps(bitrate_bps))
            .max_frame_rate(openh264::encoder::FrameRate::from_hz(fps as f32))
            .rate_control_mode(RateControlMode::Bitrate)
            .usage_type(UsageType::ScreenContentRealTime)
            .complexity(Complexity::Low)
            .profile(Profile::Baseline)
            .level(Level::Level_5_1)
            .intra_frame_period(IntraFramePeriod::from_num_frames((fps * 4).max(30)))
            .skip_frames(true)
            .num_threads(2);
        let encoder = Encoder::with_api_config(OpenH264API::from_source(), config)
            .map_err(|e| CodecError::Encoder(e.to_string()))?;
        Ok(Self {
            encoder,
            width: 0,
            height: 0,
            fps: fps.max(1),
            force_keyframe: false,
        })
    }

    pub fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    pub fn encode(
        &mut self,
        bgra: &[u8],
        stride: usize,
        width: u32,
        height: u32,
        pts_ms: u32,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        if width < 2 || height < 2 || width > MAX_ENCODE_WIDTH || height > MAX_ENCODE_HEIGHT {
            return Err(CodecError::Dimensions(width, height));
        }
        let w = (width as usize) & !1;
        let h = (height as usize) & !1;
        let i420 = bgra_to_i420(bgra, stride, width as usize, height as usize);
        let yuv = YUVBuffer::from_vec(i420, w, h);
        if self.force_keyframe {
            self.encoder.force_intra_frame();
            self.force_keyframe = false;
        }
        let bitstream = self
            .encoder
            .encode_at(&yuv, Timestamp::from_millis(pts_ms as u64))
            .map_err(|e| CodecError::Encoder(e.to_string()))?;
        let frame_type = bitstream.frame_type();
        let keyframe = matches!(frame_type, FrameType::IDR | FrameType::I);
        let data = bitstream.to_vec();
        if data.is_empty() {
            return Ok(None);
        }
        self.width = width;
        self.height = height;
        Ok(Some(EncodedFrame {
            data,
            keyframe,
            width: w as u32,
            height: h as u32,
            pts_ms,
        }))
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bt709_limited_gray_conversion() {
        let mut bgra = vec![0u8; 16 * 16 * 4];
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel[0] = 128;
            pixel[1] = 128;
            pixel[2] = 128;
            pixel[3] = 255;
        }
        let i420 = bgra_to_i420(&bgra, 64, 16, 16);
        assert_eq!(i420[0], 126);
        assert_eq!(i420[16 * 16], 128);
        assert_eq!(i420[16 * 16 + 64], 128);
    }

    #[test]
    fn hevc_encoder_emits_parameter_sets() {
        if !hevc::available() {
            return;
        }
        let mut encoder = HevcEncoder::new(2_000_000, 60).expect("HEVC encoder");
        let (w, h) = (320u32, 180u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let i = (y * w as usize + x) * 4;
                bgra[i] = 120;
                bgra[i + 1] = 110;
                bgra[i + 2] = 90;
                bgra[i + 3] = 255;
            }
        }
        let frame = encoder
            .encode(&bgra, (w * 4) as usize, w, h, 0)
            .expect("encode")
            .expect("frame");
        assert!(frame.keyframe, "first frame should be a keyframe");
        assert!(frame
            .data
            .windows(4)
            .any(|w| w == [0, 0, 0, 1] || w == [0, 0, 1, 0]));
        let types: Vec<u8> = (0..frame.data.len().saturating_sub(5))
            .filter(|&i| {
                frame.data[i] == 0
                    && frame.data[i + 1] == 0
                    && (frame.data[i + 2] == 1
                        || (frame.data[i + 2] == 0 && frame.data[i + 3] == 1))
            })
            .map(|i| (frame.data[i + if frame.data[i + 2] == 1 { 3 } else { 4 }] >> 1) & 0x3f)
            .collect();
        assert!(types.contains(&32), "VPS missing: {types:?}");
        assert!(types.contains(&33), "SPS missing: {types:?}");
        assert!(types.contains(&34), "PPS missing: {types:?}");
    }

    #[test]
    fn encoder_decoder_preserves_mid_gray() {
        let width = 320usize;
        let height = 240usize;
        let mut bgra = vec![128u8; width * height * 4];
        for pixel in bgra.chunks_mut(4) {
            pixel[3] = 255;
        }
        let mut encoder = H264Encoder::new(2_000_000, 30).expect("encoder");
        let frame = encoder
            .encode(&bgra, width * 4, width as u32, height as u32, 0)
            .expect("encode")
            .expect("frame");
        let mut decoder = openh264::decoder::Decoder::new().expect("decoder");
        let mut rgb = vec![0u8; width * height * 3];
        let mut decoded = false;
        for packet in openh264::nal_units(&frame.data) {
            if let Ok(Some(yuv)) = decoder.decode(packet) {
                yuv.write_rgb8(&mut rgb);
                decoded = true;
            }
        }
        assert!(decoded, "no decoded frame");
        let average = rgb.iter().map(|&value| value as u32).sum::<u32>() / rgb.len() as u32;
        assert!(
            (average as i32 - 128).abs() <= 8,
            "decoded mid-gray average is {average}"
        );
    }

    #[test]
    fn nv12_conversion_size_and_midgray() {
        let w = 8;
        let h = 4;
        let bgra = vec![128u8; w * h * 4];
        let nv12 = bgra_to_nv12(&bgra, w * 4, w, h);
        assert_eq!(nv12.len(), w * h * 3 / 2);
        assert_eq!(nv12[0], 126);
        assert_eq!(nv12[w * h], 128);
        assert_eq!(nv12[w * h + 1], 128);
    }

    #[test]
    fn i420_conversion_size_and_range() {
        let w = 8;
        let h = 4;
        let bgra = vec![128u8; w * h * 4];
        let yuv = bgra_to_i420(&bgra, w * 4, w, h);
        assert_eq!(yuv.len(), w * h * 3 / 2);
        assert_eq!(yuv[0], 126); // limited-range luma for mid grey
        assert_eq!(yuv[w * h], 128);
        assert_eq!(yuv[w * h + w * h / 4], 128);
    }
}
