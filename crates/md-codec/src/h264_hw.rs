//! Hardware-accelerated H.264 encoder.
//!
//! Intel Quick Sync (and equivalent vendor MFTs) expose an asynchronous Media
//! Foundation encoder that consumes D3D11 NV12 textures. The public
//! `H264Encoder` in `lib.rs` remains the OpenH264 software fallback; MeshDesk's
//! host prefers this module and falls back automatically when no hardware MFT
//! can be configured.

use crate::{CodecError, EncodedFrame};

#[cfg(windows)]
mod win {
    use super::*;
    use std::collections::VecDeque;
    use std::time::{Duration, Instant};
    use windows::core::{Interface, VARIANT};
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
        D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE,
        D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};

    const EVENT_WAIT: Duration = Duration::from_millis(40);

    /// H.264 hardware encoder backed by an async Media Foundation MFT.
    pub struct H264HwEncoder {
        transform: IMFTransform,
        events: IMFMediaEventGenerator,
        codec_api: Option<ICodecAPI>,
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        _manager: IMFDXGIDeviceManager,
        textures: Vec<ID3D11Texture2D>,
        staging: Option<ID3D11Texture2D>,
        texture_index: usize,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
        pending: VecDeque<EncodedFrame>,
        configured: bool,
        missed_outputs: u32,
        name: String,
    }

    fn init_mf() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
        }
    }

    fn mf_err(err: windows::core::Error) -> CodecError {
        CodecError::Encoder(err.to_string())
    }

    fn friendly_name(activate: &IMFActivate) -> String {
        let mut buf = [0u16; 256];
        let mut len = 0u32;
        let _ =
            unsafe { activate.GetString(&MFT_FRIENDLY_NAME_Attribute, &mut buf, Some(&mut len)) };
        String::from_utf16_lossy(&buf[..len as usize])
    }

    fn rank(name: &str) -> u8 {
        let name = name.to_ascii_lowercase();
        if name.contains("quick sync") || name.contains("qsv") || name.contains("intel") {
            0
        } else if name.contains("nvidia") || name.contains("nvenc") || name.contains("amd") {
            1
        } else if name.contains("dx12") {
            2
        } else {
            3
        }
    }

    fn hardware_encoders() -> Vec<(IMFActivate, String)> {
        init_mf();
        let input = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_NV12,
        };
        let output = MFT_REGISTER_TYPE_INFO {
            guidMajorType: MFMediaType_Video,
            guidSubtype: MFVideoFormat_H264,
        };
        let mut activates: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        let result = unsafe {
            MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_HARDWARE,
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
        let mut found: Vec<(IMFActivate, String)> = list
            .iter()
            .flatten()
            .map(|activate| (activate.clone(), friendly_name(activate)))
            .filter(|(_, name)| !name.to_ascii_lowercase().contains("software"))
            .collect();
        unsafe { CoTaskMemFree(Some(activates as *const core::ffi::c_void)) };
        found.sort_by_key(|(_, name)| rank(name));
        found
    }

    fn create_device() -> Result<(ID3D11Device, ID3D11DeviceContext), CodecError> {
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        let mut level = D3D_FEATURE_LEVEL_11_0;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )
            .map_err(|e| CodecError::Encoder(format!("create D3D11 device: {e}")))?;
        }
        let device = device.ok_or_else(|| CodecError::Encoder("D3D11 device missing".into()))?;
        let context = context.ok_or_else(|| CodecError::Encoder("D3D11 context missing".into()))?;
        Ok((device, context))
    }

    fn output_type(
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
    ) -> Result<IMFMediaType, CodecError> {
        unsafe {
            let out = MFCreateMediaType().map_err(mf_err)?;
            out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(mf_err)?;
            out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
                .map_err(mf_err)?;
            out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Main.0 as u32)
                .map_err(mf_err)?;
            let _ = out.SetUINT32(&MF_MT_MPEG2_LEVEL, eAVEncH264VLevel5_1.0 as u32);
            out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate.max(300_000))
                .map_err(mf_err)?;
            out.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)
                .map_err(mf_err)?;
            out.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)
                .map_err(mf_err)?;
            out.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)
                .map_err(mf_err)?;
            out.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)
                .map_err(mf_err)?;
            out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(mf_err)?;
            out.SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)
                .map_err(mf_err)?;
            out.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)
                .map_err(mf_err)?;
            out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)
                .map_err(mf_err)?;
            Ok(out)
        }
    }

    fn input_type(
        transform: &IMFTransform,
        width: u32,
        height: u32,
        fps: u32,
    ) -> Result<IMFMediaType, CodecError> {
        unsafe {
            // Intel's MFT advertises an NV12 subtype that includes a private
            // GUID suffix. Cloning the advertised type keeps that detail.
            let input = match transform.GetInputAvailableType(0, 0) {
                Ok(input) => input,
                Err(_) => {
                    let input = MFCreateMediaType().unwrap();
                    input
                        .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                        .map_err(mf_err)?;
                    input
                        .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
                        .map_err(mf_err)?;
                    input
                }
            };
            input
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(mf_err)?;
            input
                .SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)
                .map_err(mf_err)?;
            input
                .SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)
                .map_err(mf_err)?;
            input
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)
                .map_err(mf_err)?;
            let _ = input.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32);
            let _ = input.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32);
            let _ = input.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32);
            let _ = input.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32);
            Ok(input)
        }
    }

    impl H264HwEncoder {
        pub fn new(bitrate_bps: u32, fps: u32) -> Result<Self, CodecError> {
            init_mf();
            let (device, context) = create_device()?;
            let mut reset_token = 0u32;
            let mut manager: Option<IMFDXGIDeviceManager> = None;
            unsafe {
                MFCreateDXGIDeviceManager(&mut reset_token, &mut manager).map_err(mf_err)?;
            }
            let manager =
                manager.ok_or_else(|| CodecError::Encoder("DXGI device manager missing".into()))?;
            unsafe { manager.ResetDevice(&device, reset_token).map_err(mf_err)? };

            let mut last_error = None;
            for (activate, name) in hardware_encoders() {
                let transform: IMFTransform = match unsafe { activate.ActivateObject() } {
                    Ok(transform) => transform,
                    Err(err) => {
                        last_error = Some(format!("activate {name}: {err}"));
                        continue;
                    }
                };
                let attrs = match unsafe { transform.GetAttributes() } {
                    Ok(attrs) => attrs,
                    Err(err) => {
                        last_error = Some(format!("attributes {name}: {err}"));
                        continue;
                    }
                };
                unsafe {
                    let _ = attrs.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1);
                    let _ = attrs.SetUINT32(&MF_LOW_LATENCY, 1);
                }
                let events: IMFMediaEventGenerator = match transform.cast() {
                    Ok(events) => events,
                    Err(err) => {
                        last_error = Some(format!("event generator {name}: {err}"));
                        continue;
                    }
                };
                let codec_api = transform.cast::<ICodecAPI>().ok();
                return Ok(Self {
                    transform,
                    events,
                    codec_api,
                    device,
                    context,
                    _manager: manager,
                    textures: Vec::new(),
                    staging: None,
                    texture_index: 0,
                    width: 0,
                    height: 0,
                    fps: fps.max(1),
                    bitrate: bitrate_bps.max(300_000),
                    pending: VecDeque::new(),
                    configured: false,
                    missed_outputs: 0,
                    name,
                });
            }
            Err(CodecError::Encoder(last_error.unwrap_or_else(|| {
                "no hardware H.264 encoder available".into()
            })))
        }

        pub fn name(&self) -> &str {
            &self.name
        }

        pub fn fps(&self) -> u32 {
            self.fps
        }

        pub fn dimensions(&self) -> (u32, u32) {
            (self.width, self.height)
        }

        pub fn request_keyframe(&mut self) {
            // Hardware H.264 encoders emit an IDR when the stream is configured.
            // Mid-stream forcing through ICodecAPI puts Intel QSV into a
            // continuous gradual-refresh mode, so callers recreate the encoder
            // on display/codec changes instead.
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
            if w < 2
                || h < 2
                || width > crate::MAX_ENCODE_WIDTH
                || height > crate::MAX_ENCODE_HEIGHT
            {
                return Err(CodecError::Dimensions(width, height));
            }
            if (self.width as usize) != w || (self.height as usize) != h {
                self.configure(w as u32, h as u32)?;
            }
            let nv12 = crate::bgra_to_nv12(bgra, stride, width as usize, height as usize);

            // The async MFT tells us when it can accept a frame. Wait before
            // touching the shared texture so we never overwrite a frame the
            // encoder is still reading. While waiting, drain output events so
            // the encoder pipeline keeps moving.
            let started = Instant::now();
            let mut accepted = false;
            while started.elapsed() < EVENT_WAIT {
                match self.next_event(false) {
                    Some(event_type) if event_type == METransformNeedInput.0 => {
                        self.upload(&nv12, w, h)?;
                        self.feed(pts_ms)?;
                        accepted = true;
                        break;
                    }
                    Some(event_type) if event_type == METransformHaveOutput.0 => {
                        self.drain_output(pts_ms)?;
                    }
                    Some(_) => {}
                    None => std::thread::sleep(Duration::from_millis(1)),
                }
            }
            if !accepted {
                // No input slot opened in time. Do not return an old pending
                // frame here: it belongs to a previous timestamp and would be
                // rendered as a stale frame.
                return Ok(None);
            }
            // Give the GPU a short window to produce this frame. If it is still
            // pipelined, the next call will collect it.
            let started = Instant::now();
            while started.elapsed() < Duration::from_millis(4) {
                match self.next_event(false) {
                    Some(event_type) if event_type == METransformHaveOutput.0 => {
                        self.drain_output(pts_ms)?;
                    }
                    Some(_) => {}
                    None => break,
                }
            }
            self.drain_available(pts_ms)?;
            let frame = self.pending.pop_front();
            if frame.is_some() {
                self.missed_outputs = 0;
            } else if accepted {
                self.missed_outputs += 1;
                if self.missed_outputs > 90 {
                    return Err(CodecError::Encoder(
                        "hardware H.264 encoder produced no output".into(),
                    ));
                }
            }
            Ok(frame)
        }

        fn configure(&mut self, width: u32, height: u32) -> Result<(), CodecError> {
            if self.configured {
                unsafe {
                    let _ = self
                        .transform
                        .ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
                    let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
                }
            }
            let out_type = output_type(width, height, self.fps, self.bitrate)?;
            unsafe {
                self.transform
                    .SetOutputType(0, &out_type, 0)
                    .map_err(mf_err)?;
                self.transform
                    .ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, self._manager.as_raw() as usize)
                    .map_err(mf_err)?;
                let in_type = input_type(&self.transform, width, height, self.fps)?;
                self.transform
                    .SetInputType(0, &in_type, 0)
                    .map_err(mf_err)?;
                if let Some(api) = &self.codec_api {
                    let _ = api.SetValue(
                        &CODECAPI_AVEncCommonRateControlMode,
                        &VARIANT::from(eAVEncCommonRateControlMode_CBR.0 as u32),
                    );
                    let _ = api.SetValue(
                        &CODECAPI_AVEncCommonMeanBitRate,
                        &VARIANT::from(self.bitrate),
                    );
                    let _ = api.SetValue(&CODECAPI_AVEncCommonLowLatency, &VARIANT::from(true));
                    let _ = api.SetValue(
                        &CODECAPI_AVEncMPVGOPSize,
                        &VARIANT::from((self.fps * 2).max(30)),
                    );
                    let _ =
                        api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
                }
                self.transform
                    .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
                    .map_err(mf_err)?;
                self.transform
                    .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
                    .map_err(mf_err)?;
            }
            self.create_textures(width, height)?;
            self.width = width;
            self.height = height;
            self.configured = true;
            self.missed_outputs = 0;
            self.pending.clear();
            Ok(())
        }

        fn create_textures(&mut self, width: u32, height: u32) -> Result<(), CodecError> {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_NV12,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut textures = Vec::with_capacity(4);
            for _ in 0..4 {
                let mut texture: Option<ID3D11Texture2D> = None;
                unsafe {
                    self.device
                        .CreateTexture2D(&desc, None, Some(&mut texture))
                        .map_err(|e| CodecError::Encoder(format!("create NV12 texture: {e}")))?;
                }
                if let Some(texture) = texture {
                    textures.push(texture);
                }
            }
            let staging_desc = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..desc
            };
            let mut staging: Option<ID3D11Texture2D> = None;
            unsafe {
                self.device
                    .CreateTexture2D(&staging_desc, None, Some(&mut staging))
                    .map_err(|e| CodecError::Encoder(format!("create NV12 staging: {e}")))?;
            }
            self.textures = textures;
            self.texture_index = 0;
            self.staging = staging;
            Ok(())
        }

        fn upload(&mut self, nv12: &[u8], width: usize, height: usize) -> Result<(), CodecError> {
            let texture = self
                .textures
                .get(self.texture_index)
                .ok_or_else(|| CodecError::Encoder("NV12 texture missing".into()))?;
            let staging = self
                .staging
                .as_ref()
                .ok_or_else(|| CodecError::Encoder("NV12 staging missing".into()))?;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe {
                self.context
                    .Map(staging, 0, D3D11_MAP_WRITE, 0, Some(&mut mapped))
                    .map_err(|e| CodecError::Encoder(format!("map NV12 staging: {e}")))?;
            }
            let y_size = width * height;
            let y_pitch = mapped.RowPitch as usize;
            let dst = mapped.pData as *mut u8;
            unsafe {
                for row in 0..height {
                    std::ptr::copy_nonoverlapping(
                        nv12.as_ptr().add(row * width),
                        dst.add(row * y_pitch),
                        width,
                    );
                }
                let uv = nv12.as_ptr().add(y_size);
                let uv_dst = dst.add(y_pitch * height);
                for row in 0..height / 2 {
                    std::ptr::copy_nonoverlapping(
                        uv.add(row * width),
                        uv_dst.add(row * y_pitch),
                        width,
                    );
                }
                self.context.Unmap(staging, 0);
                self.context.CopyResource(texture, staging);
                self.context.Flush();
            }
            Ok(())
        }

        fn feed(&mut self, pts_ms: u32) -> Result<(), CodecError> {
            let texture = self
                .textures
                .get(self.texture_index)
                .ok_or_else(|| CodecError::Encoder("NV12 texture missing".into()))?;
            let buffer = unsafe {
                MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, texture, 0, false)
                    .map_err(mf_err)?
            };
            let sample = unsafe { MFCreateSample().map_err(mf_err)? };
            unsafe {
                sample.AddBuffer(&buffer).map_err(mf_err)?;
                sample
                    .SetSampleTime((pts_ms as i64) * 10_000)
                    .map_err(mf_err)?;
                sample
                    .SetSampleDuration((10_000_000 / self.fps.max(1)) as i64)
                    .map_err(mf_err)?;
                self.transform
                    .ProcessInput(0, &sample, 0)
                    .map_err(|e| CodecError::Encoder(format!("hardware H.264 input: {e}")))?;
            }
            self.texture_index = (self.texture_index + 1) % self.textures.len().max(1);
            Ok(())
        }

        fn next_event(&self, wait: bool) -> Option<i32> {
            let flags = if wait {
                MF_EVENT_FLAG_NONE
            } else {
                MF_EVENT_FLAG_NO_WAIT
            };
            unsafe {
                match self.events.GetEvent(flags) {
                    Ok(event) => event.GetType().ok().map(|value| value as i32),
                    Err(_) => None,
                }
            }
        }

        fn drain_available(&mut self, pts_ms: u32) -> Result<(), CodecError> {
            loop {
                match self.next_event(false) {
                    Some(event_type) if event_type == METransformHaveOutput.0 => {
                        self.drain_output(pts_ms)?;
                    }
                    Some(_) => {}
                    None => break,
                }
            }
            Ok(())
        }

        fn drain_output(&mut self, pts_ms: u32) -> Result<(), CodecError> {
            loop {
                let info = unsafe { self.transform.GetOutputStreamInfo(0) }.map_err(mf_err)?;
                let provides = info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
                let capacity = (self.width * self.height * 2).max(1 << 20);
                let provided = if provides {
                    None
                } else {
                    let sample = unsafe { MFCreateSample().map_err(mf_err)? };
                    let buffer = unsafe { MFCreateMemoryBuffer(capacity).map_err(mf_err)? };
                    unsafe {
                        sample.AddBuffer(&buffer).map_err(mf_err)?;
                    }
                    Some(sample)
                };
                let mut output = MFT_OUTPUT_DATA_BUFFER {
                    dwStreamID: 0,
                    pSample: std::mem::ManuallyDrop::new(provided),
                    dwStatus: 0,
                    pEvents: std::mem::ManuallyDrop::new(None),
                };
                let mut status = 0u32;
                let result = unsafe {
                    self.transform
                        .ProcessOutput(0, std::slice::from_mut(&mut output), &mut status)
                };
                match result {
                    Ok(()) => {
                        let sample = output.pSample.take();
                        let Some(sample) = sample else {
                            break;
                        };
                        let buffer = unsafe {
                            sample
                                .GetBufferByIndex(0)
                                .map_err(|e| CodecError::Encoder(format!("H.264 buffer: {e}")))?
                        };
                        let len = unsafe { buffer.GetCurrentLength().unwrap_or(0) } as usize;
                        if len > 0 {
                            let mut ptr = std::ptr::null_mut();
                            let mut max = 0u32;
                            unsafe {
                                buffer
                                    .Lock(&mut ptr, None, Some(&mut max))
                                    .map_err(mf_err)?;
                                let data = std::slice::from_raw_parts(ptr, len).to_vec();
                                let _ = buffer.Unlock();
                                let sample_pts = sample
                                    .GetSampleTime()
                                    .ok()
                                    .filter(|time| *time >= 0)
                                    .map(|time| (time / 10_000) as u32)
                                    .unwrap_or(pts_ms);
                                if std::env::var_os("MESHDESK_CODEC_DEBUG").is_some() {
                                    eprintln!("[h264-hw] len={len} status={status} pts={sample_pts} head={:02x?}", &data[..data.len().min(12)]);
                                }
                                self.pending.push_back(EncodedFrame {
                                    keyframe: is_keyframe(&data),
                                    data,
                                    width: self.width,
                                    height: self.height,
                                    pts_ms: sample_pts,
                                });
                                self.missed_outputs = 0;
                            }
                        }
                        if status & MFT_OUTPUT_DATA_BUFFER_INCOMPLETE.0 as u32 != 0 {
                            continue;
                        }
                        break;
                    }
                    Err(err) if err.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                        self.accept_stream_change()?;
                        break;
                    }
                    Err(err) if err.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                    Err(err) => {
                        return Err(CodecError::Encoder(format!("hardware H.264 output: {err}")));
                    }
                }
            }
            Ok(())
        }

        fn accept_stream_change(&mut self) -> Result<(), CodecError> {
            // A stream change means the MFT has a new output type (usually a
            // new resolution). Pick the H.264 type explicitly instead of
            // blindly accepting index 0, then refresh the frame size used by
            // the next upload.
            unsafe {
                let mut selected = None;
                for index in 0..8 {
                    let Ok(out) = self.transform.GetOutputAvailableType(0, index) else {
                        break;
                    };
                    if out.GetGUID(&MF_MT_SUBTYPE).ok() == Some(MFVideoFormat_H264) {
                        selected = Some(out);
                        break;
                    }
                }
                let out = selected.ok_or_else(|| {
                    CodecError::Encoder("no H.264 output type after stream change".into())
                })?;
                self.transform.SetOutputType(0, &out, 0).map_err(mf_err)?;
                if let Ok(current) = self.transform.GetOutputCurrentType(0) {
                    if let Ok(size) = current.GetUINT64(&MF_MT_FRAME_SIZE) {
                        self.width = (size >> 32) as u32;
                        self.height = (size & 0xffff_ffff) as u32;
                    }
                }
            }
            Ok(())
        }
    }

    impl Drop for H264HwEncoder {
        fn drop(&mut self) {
            unsafe {
                let _ = self
                    .transform
                    .ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
                let _ = self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            }
        }
    }

    fn is_keyframe(data: &[u8]) -> bool {
        let mut i = 0;
        while i + 4 < data.len() {
            if data[i] == 0 && data[i + 1] == 0 && (data[i + 2] == 1 || (data[i + 3] == 1)) {
                let start = if data[i + 2] == 1 { 3 } else { 4 };
                if i + start < data.len() {
                    let nal = data[i + start] & 0x1f;
                    if nal == 5 {
                        return true;
                    }
                }
                i += start + 1;
            } else {
                i += 1;
            }
        }
        false
    }

    pub fn available() -> bool {
        encoder_name().is_some()
    }

    pub fn encoder_name() -> Option<String> {
        hardware_encoders().into_iter().next().map(|(_, name)| name)
    }
}

#[cfg(windows)]
pub use win::{available, encoder_name, H264HwEncoder};

#[cfg(not(windows))]
pub fn available() -> bool {
    false
}

#[cfg(not(windows))]
pub fn encoder_name() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub struct H264HwEncoder;

#[cfg(not(windows))]
impl H264HwEncoder {
    pub fn new(_bitrate_bps: u32, _fps: u32) -> Result<Self, CodecError> {
        Err(CodecError::Encoder(
            "hardware H.264 encoding is only available on Windows".into(),
        ))
    }

    pub fn name(&self) -> &str {
        "unavailable"
    }

    pub fn fps(&self) -> u32 {
        0
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (0, 0)
    }

    pub fn request_keyframe(&mut self) {}

    pub fn encode(
        &mut self,
        _bgra: &[u8],
        _stride: usize,
        _width: u32,
        _height: u32,
        _pts_ms: u32,
    ) -> Result<Option<EncodedFrame>, CodecError> {
        Err(CodecError::Encoder(
            "hardware H.264 encoding is only available on Windows".into(),
        ))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn hardware_encoder_emits_idr_when_available() {
        if !available() {
            return;
        }
        let mut encoder = match H264HwEncoder::new(2_000_000, 60) {
            Ok(encoder) => encoder,
            Err(_) => return,
        };
        let (w, h) = (640u32, 360u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for pixel in bgra.as_chunks_mut::<4>().0 {
            pixel[0] = 90;
            pixel[1] = 110;
            pixel[2] = 120;
            pixel[3] = 255;
        }
        let mut frame = None;
        for n in 0..4u32 {
            match encoder.encode(&bgra, (w * 4) as usize, w, h, n * 16) {
                Ok(Some(encoded)) => {
                    frame = Some(encoded);
                    break;
                }
                Ok(None) => {}
                Err(_) => return,
            }
        }
        let frame = frame.expect("hardware H.264 frame");
        assert!(frame.keyframe, "first hardware frame should be an IDR");
        assert!(frame.data.windows(4).any(|w| w == [0, 0, 0, 1]));
    }
}
