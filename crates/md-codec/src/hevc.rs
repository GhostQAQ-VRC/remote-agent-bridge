//! H.265/HEVC encoder backed by a Windows Media Foundation synchronous MFT.
//!
//! The encoder emits Annex-B with VPS/SPS/PPS on keyframes. MeshDesk's WebCodecs
//! path converts those parameter sets into an `hvcC` description and sends
//! length-prefixed slices to the decoder.

use crate::{CodecError, EncodedFrame};

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{Interface, VARIANT};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};

    pub struct HevcEncoder {
        transform: IMFTransform,
        codec_api: Option<ICodecAPI>,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
        force_keyframe: bool,
    }

    fn init_mf() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
        }
    }

    fn sync_encoders() -> Vec<IMFActivate> {
        init_mf();
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_NV12,
        };
        let output = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_HEVC,
        };
        let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        let result = unsafe {
            MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SYNCMFT,
                Some(&input),
                Some(&output),
                &mut activates,
                &mut count,
            )
        };
        if result.is_err() || activates.is_null() || count == 0 {
            return Vec::new();
        }
        let list = unsafe { std::slice::from_raw_parts(activates, count as usize) };
        let mut sync = Vec::new();
        for activate in list.iter().flatten() {
            let attrs: Result<windows::Win32::Media::MediaFoundation::IMFAttributes, _> =
                activate.cast();
            let is_async = attrs
                .as_ref()
                .ok()
                .and_then(|attrs| unsafe { attrs.GetUINT32(&MF_TRANSFORM_ASYNC).ok() })
                .unwrap_or(0);
            if is_async == 0 {
                sync.push(activate.clone());
            }
        }
        unsafe { CoTaskMemFree(Some(activates as *const core::ffi::c_void)) };
        sync
    }

    pub fn available() -> bool {
        !sync_encoders().is_empty()
    }

    fn make_output_type(
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
    ) -> Result<IMFMediaType, CodecError> {
        unsafe {
            let out_type = MFCreateMediaType().map_err(mf_err)?;
            out_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(mf_err)?;
            out_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_HEVC)
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH265VProfile_Main_420_8.0 as u32)
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_AVG_BITRATE, bitrate.max(300_000))
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)
                .map_err(mf_err)?;
            out_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(mf_err)?;
            out_type
                .SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)
                .map_err(mf_err)?;
            out_type
                .SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)
                .map_err(mf_err)?;
            out_type
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)
                .map_err(mf_err)?;
            Ok(out_type)
        }
    }

    fn make_input_type(width: u32, height: u32, fps: u32) -> Result<IMFMediaType, CodecError> {
        unsafe {
            let in_type = MFCreateMediaType().map_err(mf_err)?;
            in_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(mf_err)?;
            in_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
                .map_err(mf_err)?;
            in_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(mf_err)?;
            in_type
                .SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)
                .map_err(mf_err)?;
            in_type
                .SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)
                .map_err(mf_err)?;
            in_type
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)
                .map_err(mf_err)?;
            in_type
                .SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)
                .map_err(mf_err)?;
            Ok(in_type)
        }
    }

    impl HevcEncoder {
        pub fn new(bitrate_bps: u32, fps: u32) -> Result<Self, CodecError> {
            let encoders = sync_encoders();
            let activate = encoders.first().ok_or_else(|| {
                CodecError::Encoder("no synchronous HEVC encoder available".into())
            })?;
            let transform: IMFTransform = unsafe {
                activate
                    .ActivateObject()
                    .map_err(|e| CodecError::Encoder(format!("activate HEVC MFT: {e}")))?
            };
            let fps = fps.max(1);
            unsafe {
                // Encoders expect the output type first, then the input type.
                let out_type = make_output_type(1920, 1080, fps, bitrate_bps)?;
                transform.SetOutputType(0, &out_type, 0).map_err(mf_err)?;
                let in_type = make_input_type(1920, 1080, fps)?;
                transform.SetInputType(0, &in_type, 0).map_err(mf_err)?;

                let codec_api = transform.cast::<ICodecAPI>().ok();
                if let Some(api) = &codec_api {
                    let _ = api.SetValue(
                        &CODECAPI_AVEncCommonRateControlMode,
                        &VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32),
                    );
                    let _ = api.SetValue(
                        &CODECAPI_AVEncCommonMeanBitRate,
                        &VARIANT::from(bitrate_bps.max(300_000)),
                    );
                    let _ = api.SetValue(&CODECAPI_AVEncCommonLowLatency, &VARIANT::from(true));
                    let _ =
                        api.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from((fps * 2).max(30)));
                    let _ =
                        api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
                }
                Ok(Self {
                    transform,
                    codec_api,
                    width: 0,
                    height: 0,
                    fps,
                    bitrate: bitrate_bps.max(300_000),
                    force_keyframe: true,
                })
            }
        }

        pub fn request_keyframe(&mut self) {
            self.force_keyframe = true;
        }

        pub fn fps(&self) -> u32 {
            self.fps
        }

        pub fn dimensions(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        pub fn encode(
            &mut self,
            bgra: &[u8],
            stride: usize,
            width: u32,
            height: u32,
            pts_ms: u32,
        ) -> Result<Option<EncodedFrame>, CodecError> {
            let w = (width as usize) & !1;
            let h = (height as usize) & !1;
            if w < 2 || h < 2 {
                return Err(CodecError::Dimensions(width, height));
            }
            if (self.width as usize) != w || (self.height as usize) != h {
                self.reconfigure(w as u32, h as u32)?;
            }
            let nv12 = bgra_to_nv12_bt709(bgra, stride, width as usize, height as usize);

            unsafe {
                let sample = MFCreateSample().map_err(mf_err)?;
                let buffer = MFCreateMemoryBuffer(nv12.len() as u32).map_err(mf_err)?;
                let mut ptr = std::ptr::null_mut();
                let mut max = 0u32;
                buffer
                    .Lock(&mut ptr, None, Some(&mut max))
                    .map_err(mf_err)?;
                std::ptr::copy_nonoverlapping(nv12.as_ptr(), ptr, nv12.len());
                buffer.Unlock().map_err(mf_err)?;
                buffer.SetCurrentLength(nv12.len() as u32).map_err(mf_err)?;
                sample.AddBuffer(&buffer).map_err(mf_err)?;
                let duration = (10_000_000 / self.fps.max(1)) as i64;
                sample
                    .SetSampleTime((pts_ms as i64) * 10_000)
                    .map_err(mf_err)?;
                sample.SetSampleDuration(duration).map_err(mf_err)?;

                if self.force_keyframe {
                    if let Some(api) = &self.codec_api {
                        let _ =
                            api.SetValue(&CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(true));
                    }
                    self.force_keyframe = false;
                }

                if let Err(err) = self.transform.ProcessInput(0, &sample, 0) {
                    return Err(CodecError::Encoder(format!("HEVC input: {err}")));
                }

                let capacity = (w * h * 2).max(1 << 20) as u32;
                let out_sample = MFCreateSample().map_err(mf_err)?;
                let out_buffer = MFCreateMemoryBuffer(capacity).map_err(mf_err)?;
                out_sample.AddBuffer(&out_buffer).map_err(mf_err)?;
                let mut output = MFT_OUTPUT_DATA_BUFFER {
                    dwStreamID: 0,
                    pSample: std::mem::ManuallyDrop::new(Some(out_sample)),
                    dwStatus: 0,
                    pEvents: std::mem::ManuallyDrop::new(None),
                };
                let mut status = 0u32;
                let processed =
                    self.transform
                        .ProcessOutput(0, std::slice::from_mut(&mut output), &mut status);
                // Take the sample out of ManuallyDrop before handling errors:
                // otherwise early returns leak the COM sample.
                let sample = output.pSample.take();
                match processed {
                    Ok(()) => {}
                    Err(err) if err.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(None),
                    Err(err) => {
                        return Err(CodecError::Encoder(format!("HEVC output: {err}")));
                    }
                }
                let Some(sample) = sample else {
                    return Ok(None);
                };
                let buffer = sample
                    .GetBufferByIndex(0)
                    .map_err(|e| CodecError::Encoder(format!("HEVC buffer: {e}")))?;
                let len = buffer.GetCurrentLength().unwrap_or(0) as usize;
                if len == 0 {
                    return Ok(None);
                }
                buffer
                    .Lock(&mut ptr, None, Some(&mut max))
                    .map_err(mf_err)?;
                let data = std::slice::from_raw_parts(ptr, len).to_vec();
                let _ = buffer.Unlock();
                let keyframe = is_keyframe(&data);
                self.width = w as u32;
                self.height = h as u32;
                Ok(Some(EncodedFrame {
                    data,
                    keyframe,
                    width: w as u32,
                    height: h as u32,
                    pts_ms,
                }))
            }
        }

        fn reconfigure(&mut self, width: u32, height: u32) -> Result<(), CodecError> {
            unsafe {
                let out_type = make_output_type(width, height, self.fps, self.bitrate)?;
                self.transform
                    .SetOutputType(0, &out_type, 0)
                    .map_err(mf_err)?;
                let in_type = make_input_type(width, height, self.fps)?;
                self.transform
                    .SetInputType(0, &in_type, 0)
                    .map_err(mf_err)?;
            }
            self.width = width;
            self.height = height;
            self.force_keyframe = true;
            Ok(())
        }
    }

    fn mf_err(err: windows::core::Error) -> CodecError {
        CodecError::Encoder(err.to_string())
    }

    /// BGRA -> NV12 using BT.709 limited range, matching the HEVC VUI we signal.
    fn bgra_to_nv12_bt709(bgra: &[u8], stride: usize, width: usize, height: usize) -> Vec<u8> {
        let w = width & !1;
        let h = height & !1;
        let y_size = w * h;
        let uv_w = w / 2;
        let uv_h = h / 2;
        let mut out = vec![0u8; y_size + uv_w * uv_h * 2];
        for row in 0..h {
            let src = &bgra[row * stride..row * stride + w * 4];
            for x in 0..w {
                let b = src[x * 4] as i32;
                let g = src[x * 4 + 1] as i32;
                let r = src[x * 4 + 2] as i32;
                let y = ((47 * r + 157 * g + 16 * b + 128) >> 8) + 16;
                out[row * w + x] = y.clamp(16, 235) as u8;
            }
        }
        for row in 0..uv_h {
            let row0 = &bgra[(row * 2) * stride..];
            let row1 = &bgra[(row * 2 + 1) * stride..];
            for x in 0..uv_w {
                let x0 = x * 2 * 4;
                let mut sum_b = 0;
                let mut sum_g = 0;
                let mut sum_r = 0;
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
                let index = y_size + (row * uv_w + x) * 2;
                out[index] = u.clamp(16, 240) as u8;
                out[index + 1] = v.clamp(16, 240) as u8;
            }
        }
        out
    }

    fn is_keyframe(data: &[u8]) -> bool {
        let mut i = 0;
        while i + 4 < data.len() {
            if data[i] == 0 && data[i + 1] == 0 && (data[i + 2] == 1 || (data[i + 3] == 1)) {
                let sc = if data[i + 2] == 1 { 3 } else { 4 };
                if i + sc < data.len() {
                    let nal = (data[i + sc] >> 1) & 0x3f;
                    if (16..=21).contains(&nal) {
                        return true;
                    }
                }
                i += sc + 1;
            } else {
                i += 1;
            }
        }
        false
    }
}

#[cfg(windows)]
pub use win::{available, HevcEncoder};

#[cfg(not(windows))]
pub fn available() -> bool {
    false
}

#[cfg(not(windows))]
pub struct HevcEncoder;

#[cfg(not(windows))]
impl HevcEncoder {
    pub fn new(_bitrate_bps: u32, _fps: u32) -> Result<Self, CodecError> {
        Err(CodecError::Encoder(
            "HEVC encoding is only available on Windows".into(),
        ))
    }

    pub fn request_keyframe(&mut self) {}

    pub fn fps(&self) -> u32 {
        0
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (0, 0)
    }

    pub fn encode(
        &mut self,
        _bgra: &[u8],
        _stride: usize,
        _width: u32,
        _height: u32,
        _pts_ms: u32,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        Err(CodecError::Encoder(
            "HEVC encoding is only available on Windows".into(),
        ))
    }
}
