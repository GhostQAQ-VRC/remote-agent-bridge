use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub scale: f64,
    pub name: String,
    pub primary: bool,
    #[serde(default)]
    pub refresh_hz: u32,
}

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub display: DisplayInfo,
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub bgra: Vec<u8>,
    pub pts_ms: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("screen capture is not supported on this platform")]
    Unsupported,
    #[error("display {0} not found")]
    DisplayNotFound(i32),
    #[error("capture failed: {0}")]
    Backend(String),
}

#[cfg(windows)]
mod win {
    use super::{CaptureError, CapturedFrame, DisplayInfo};
    use std::time::Instant;
    use windows::core::Interface;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{BOOL, HMODULE, RECT};
    use windows::Win32::Graphics::Direct3D::{
        D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_9_1,
    };
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
        D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_COLOR_SPACE_TYPE, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB, DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, DXGI_SAMPLE_DESC,
    };
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1, IDXGIOutput5, IDXGIOutput6,
        IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_WAIT_TIMEOUT,
        DXGI_OUTDUPL_FRAME_INFO,
    };
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO, BI_RGB, CAPTUREBLT,
        DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFOEXW, ROP_CODE, SRCCOPY,
    };
    use windows::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorInfo, CURSORINFO, CURSOR_SHOWING, MONITORINFOF_PRIMARY,
    };

    struct OutputTarget {
        display: DisplayInfo,
        adapter: IDXGIAdapter1,
        output: IDXGIOutput1,
    }

    fn wide_to_string(wide: &[u16]) -> String {
        let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
        String::from_utf16_lossy(&wide[..end])
    }

    unsafe fn enumerate_outputs() -> Result<Vec<OutputTarget>, CaptureError> {
        unsafe {
            let factory: IDXGIFactory1 =
                CreateDXGIFactory1().map_err(|e| CaptureError::Backend(e.to_string()))?;
            let mut targets = Vec::new();
            let mut adapter_index = 0u32;
            let mut next_id = 0i32;
            while let Ok(adapter) = factory.EnumAdapters1(adapter_index) {
                let mut output_index = 0u32;
                while let Ok(output) = adapter.EnumOutputs(output_index) {
                    let desc = match output.GetDesc() {
                        Ok(d) => d,
                        Err(_) => {
                            output_index += 1;
                            continue;
                        }
                    };
                    if desc.AttachedToDesktop == BOOL(0) {
                        output_index += 1;
                        continue;
                    }
                    let rect: RECT = desc.DesktopCoordinates;
                    let mut monitor: MONITORINFOEXW = MONITORINFOEXW::default();
                    monitor.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
                    let primary = GetMonitorInfoW(desc.Monitor, &mut monitor.monitorInfo)
                        != BOOL(0)
                        && (monitor.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
                    let device_name = wide_to_string(&monitor.szDevice).replace("\\\\.\\", "");
                    let name = if device_name.is_empty() {
                        format!("显示器 {}", targets.len() + 1)
                    } else {
                        format!("显示器 {} · {}", targets.len() + 1, device_name)
                    };
                    let mut devmode = DEVMODEW {
                        dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                        ..Default::default()
                    };
                    let refresh_hz = if EnumDisplaySettingsW(
                        PCWSTR(monitor.szDevice.as_ptr()),
                        ENUM_CURRENT_SETTINGS,
                        &mut devmode,
                    )
                    .as_bool()
                    {
                        devmode.dmDisplayFrequency.max(1)
                    } else {
                        60
                    };
                    let mut dpi_x = 96u32;
                    let mut dpi_y = 96u32;
                    let scale = if GetDpiForMonitor(
                        desc.Monitor,
                        MDT_EFFECTIVE_DPI,
                        &mut dpi_x,
                        &mut dpi_y,
                    )
                    .is_ok()
                    {
                        (dpi_x as f64 / 96.0).max(1.0)
                    } else {
                        1.0
                    };
                    let display = DisplayInfo {
                        id: next_id,
                        x: rect.left,
                        y: rect.top,
                        w: (rect.right - rect.left).max(1) as u32,
                        h: (rect.bottom - rect.top).max(1) as u32,
                        scale,
                        name,
                        primary,
                        refresh_hz,
                    };
                    let Ok(output1) = output.cast::<IDXGIOutput1>() else {
                        output_index += 1;
                        continue;
                    };
                    targets.push(OutputTarget {
                        display,
                        adapter: adapter.clone(),
                        output: output1,
                    });
                    next_id += 1;
                    output_index += 1;
                }
                adapter_index += 1;
            }
            Ok(targets)
        }
    }

    pub fn list_displays() -> Result<Vec<DisplayInfo>, CaptureError> {
        let targets = unsafe { enumerate_outputs()? };
        Ok(targets.into_iter().map(|t| t.display).collect())
    }

    fn create_device(
        adapter: &IDXGIAdapter1,
    ) -> Result<(ID3D11Device, ID3D11DeviceContext), CaptureError> {
        unsafe {
            let mut device: Option<ID3D11Device> = None;
            let mut context: Option<ID3D11DeviceContext> = None;
            let levels = [
                D3D_FEATURE_LEVEL_11_0,
                D3D_FEATURE_LEVEL_10_0,
                D3D_FEATURE_LEVEL_9_1,
            ];
            D3D11CreateDevice(
                adapter,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|e| CaptureError::Backend(format!("D3D11CreateDevice: {e}")))?;
            let device = device.ok_or_else(|| CaptureError::Backend("no D3D11 device".into()))?;
            let context =
                context.ok_or_else(|| CaptureError::Backend("no D3D11 context".into()))?;
            Ok((device, context))
        }
    }

    fn srgb_encode(linear: f32) -> u8 {
        let c = linear.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round().clamp(0.0, 255.0) as u8
    }

    fn pq_eotf(code: f32) -> f32 {
        let c = code.clamp(0.0, 1.0);
        let m1 = 2610.0 / 16384.0;
        let m2 = 2523.0 / 32.0;
        let c1 = 3424.0 / 4096.0;
        let c2 = 2413.0 / 128.0;
        let c3 = 2392.0 / 128.0;
        let vp = c.powf(1.0 / m2);
        ((vp - c1).max(0.0) / (c2 - c3 * vp))
            .max(0.0)
            .powf(1.0 / m1)
    }

    fn is_pq(color_space: DXGI_COLOR_SPACE_TYPE) -> bool {
        // DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 == 12
        color_space.0 == 12
    }

    fn is_sc_rgb(color_space: DXGI_COLOR_SPACE_TYPE) -> bool {
        // DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709 == 1
        color_space.0 == 1
    }

    /// Convert the duplicated desktop surface to top-down BGRA8.
    ///
    /// Intel GPUs (and Windows Advanced Color) may return an FP16 scRGB surface
    /// even when the output is SDR; a naive BGRA8 staging copy then produces a
    /// (nearly) black, low-contrast image. Convert the actual format here.
    fn convert_to_bgra8(
        format: DXGI_FORMAT,
        color_space: DXGI_COLOR_SPACE_TYPE,
        src: &[u8],
        row_pitch: usize,
        width: usize,
        height: usize,
    ) -> Vec<u8> {
        let mut out = vec![0u8; width * height * 4];
        if width == 0 || height == 0 || row_pitch == 0 || src.len() < row_pitch * height {
            return out;
        }
        let pq = is_pq(color_space);
        let linear_surface = is_sc_rgb(color_space) || format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        if format == DXGI_FORMAT_B8G8R8A8_UNORM || format == DXGI_FORMAT_B8G8R8A8_UNORM_SRGB {
            for y in 0..height {
                let src_row = &src[y * row_pitch..y * row_pitch + width * 4];
                out[y * width * 4..(y + 1) * width * 4].copy_from_slice(src_row);
            }
        } else if format == DXGI_FORMAT_R8G8B8A8_UNORM || format == DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
        {
            for y in 0..height {
                let src_row = &src[y * row_pitch..];
                for x in 0..width {
                    let idx = x * 4;
                    let o = (y * width + x) * 4;
                    out[o] = src_row[idx + 2];
                    out[o + 1] = src_row[idx + 1];
                    out[o + 2] = src_row[idx];
                    out[o + 3] = 255;
                }
            }
        } else if format == DXGI_FORMAT_R10G10B10A2_UNORM {
            for y in 0..height {
                let src_row = &src[y * row_pitch..];
                for x in 0..width {
                    let idx = x * 4;
                    let word = u32::from_le_bytes([
                        src_row[idx],
                        src_row[idx + 1],
                        src_row[idx + 2],
                        src_row[idx + 3],
                    ]);
                    let r10 = (word & 0x3ff) as f32 / 1023.0;
                    let g10 = ((word >> 10) & 0x3ff) as f32 / 1023.0;
                    let b10 = ((word >> 20) & 0x3ff) as f32 / 1023.0;
                    let (r, g, b) = if pq {
                        let ref_white = 203.0;
                        (
                            srgb_encode(pq_eotf(r10) * 10000.0 / ref_white),
                            srgb_encode(pq_eotf(g10) * 10000.0 / ref_white),
                            srgb_encode(pq_eotf(b10) * 10000.0 / ref_white),
                        )
                    } else if linear_surface {
                        (srgb_encode(r10), srgb_encode(g10), srgb_encode(b10))
                    } else {
                        (
                            (r10 * 255.0).round() as u8,
                            (g10 * 255.0).round() as u8,
                            (b10 * 255.0).round() as u8,
                        )
                    };
                    let o = (y * width + x) * 4;
                    out[o] = b;
                    out[o + 1] = g;
                    out[o + 2] = r;
                    out[o + 3] = 255;
                }
            }
        } else if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
            for y in 0..height {
                let src_row = &src[y * row_pitch..];
                for x in 0..width {
                    let idx = x * 8;
                    let r =
                        half::f16::from_bits(u16::from_le_bytes([src_row[idx], src_row[idx + 1]]))
                            .to_f32();
                    let g = half::f16::from_bits(u16::from_le_bytes([
                        src_row[idx + 2],
                        src_row[idx + 3],
                    ]))
                    .to_f32();
                    let b = half::f16::from_bits(u16::from_le_bytes([
                        src_row[idx + 4],
                        src_row[idx + 5],
                    ]))
                    .to_f32();
                    let o = (y * width + x) * 4;
                    out[o] = srgb_encode(b);
                    out[o + 1] = srgb_encode(g);
                    out[o + 2] = srgb_encode(r);
                    out[o + 3] = 255;
                }
            }
        } else if row_pitch >= width * 4 {
            // Unknown format: best-effort copy.
            for y in 0..height {
                let src_row = &src[y * row_pitch..y * row_pitch + width * 4];
                out[y * width * 4..(y + 1) * width * 4].copy_from_slice(src_row);
            }
        }
        out
    }

    fn current_cursor(display: &DisplayInfo) -> Option<(i32, i32)> {
        unsafe {
            let mut info = CURSORINFO {
                cbSize: std::mem::size_of::<CURSORINFO>() as u32,
                ..Default::default()
            };
            if GetCursorInfo(&mut info).is_err() {
                return None;
            }
            if (info.flags.0 & CURSOR_SHOWING.0) == 0 {
                return None;
            }
            let x = info.ptScreenPos.x - display.x;
            let y = info.ptScreenPos.y - display.y;
            if x < 0 || y < 0 || x as u32 >= display.w || y as u32 >= display.h {
                return None;
            }
            Some((x, y))
        }
    }

    fn frame_is_black(buffer: &[u8]) -> bool {
        buffer.iter().step_by(4096).all(|&byte| byte == 0)
    }

    fn frame_hash(buffer: &[u8]) -> u64 {
        let mut hash = 1_469_598_103_934_665_603u64;
        for byte in buffer.iter().step_by(16) {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(1_099_511_628_211);
        }
        hash
    }

    /// GDI BitBlt capture. Automatic fallback when an Intel/HDR driver hands out an
    /// FP16 desktop surface that cannot be read back through DXGI duplication.
    struct GdiCapturer {
        display: DisplayInfo,
        screen_dc: HDC,
        mem_dc: HDC,
        bitmap: HBITMAP,
        old_bitmap: HGDIOBJ,
        buffer: Vec<u8>,
        bmi: BITMAPINFO,
        start: Instant,
        last_pts: u32,
        last_hash: u64,
        last_cursor: Option<(i32, i32)>,
    }

    impl GdiCapturer {
        fn new(display: &DisplayInfo) -> Result<Self, CaptureError> {
            let width = display.w as i32;
            let height = display.h as i32;
            if width <= 0 || height <= 0 {
                return Err(CaptureError::Backend("invalid display size".into()));
            }
            unsafe {
                let screen_dc = GetDC(None);
                if screen_dc.0.is_null() {
                    return Err(CaptureError::Backend("GetDC failed".into()));
                }
                let mem_dc = CreateCompatibleDC(screen_dc);
                if mem_dc.0.is_null() {
                    let _ = ReleaseDC(None, screen_dc);
                    return Err(CaptureError::Backend("CreateCompatibleDC failed".into()));
                }
                let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
                if bitmap.0.is_null() {
                    let _ = DeleteDC(mem_dc);
                    let _ = ReleaseDC(None, screen_dc);
                    return Err(CaptureError::Backend(
                        "CreateCompatibleBitmap failed".into(),
                    ));
                }
                let old_bitmap = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
                let mut bmi = BITMAPINFO::default();
                bmi.bmiHeader.biSize =
                    std::mem::size_of::<windows::Win32::Graphics::Gdi::BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = width;
                bmi.bmiHeader.biHeight = -height; // top-down
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB.0;
                bmi.bmiHeader.biSizeImage = (width * height * 4) as u32;
                Ok(Self {
                    display: display.clone(),
                    screen_dc,
                    mem_dc,
                    bitmap,
                    old_bitmap,
                    buffer: vec![0u8; (width as usize) * (height as usize) * 4],
                    bmi,
                    start: Instant::now(),
                    last_pts: 0,
                    last_hash: 0,
                    last_cursor: None,
                })
            }
        }

        fn capture(&mut self) -> Result<Option<CapturedFrame>, CaptureError> {
            let width = self.display.w as i32;
            let height = self.display.h as i32;
            unsafe {
                let rop = ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0);
                BitBlt(
                    self.mem_dc,
                    0,
                    0,
                    width,
                    height,
                    self.screen_dc,
                    self.display.x,
                    self.display.y,
                    rop,
                )
                .map_err(|err| CaptureError::Backend(format!("BitBlt: {err}")))?;
                let lines = GetDIBits(
                    self.mem_dc,
                    self.bitmap,
                    0,
                    height as u32,
                    Some(self.buffer.as_mut_ptr() as *mut core::ffi::c_void),
                    &mut self.bmi,
                    DIB_RGB_COLORS,
                );
                if lines == 0 {
                    return Err(CaptureError::Backend("GetDIBits failed".into()));
                }
            }
            let cursor = current_cursor(&self.display);
            let hash = frame_hash(&self.buffer);
            if hash == self.last_hash && cursor == self.last_cursor {
                return Ok(None);
            }
            self.last_hash = hash;
            self.last_cursor = cursor;
            composite_cursor(
                &mut self.buffer,
                self.display.w as usize,
                self.display.h as usize,
                &self.display,
            );
            let elapsed = self.start.elapsed().as_millis() as u32;
            let pts = elapsed.max(self.last_pts);
            self.last_pts = pts;
            let pixels = std::mem::take(&mut self.buffer);
            self.buffer = vec![0u8; width as usize * height as usize * 4];
            Ok(Some(CapturedFrame {
                display: self.display.clone(),
                width: self.display.w,
                height: self.display.h,
                stride: self.display.w as usize * 4,
                bgra: pixels,
                pts_ms: pts,
            }))
        }
    }

    impl Drop for GdiCapturer {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.mem_dc, self.old_bitmap);
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
                let _ = DeleteDC(self.mem_dc);
                let _ = ReleaseDC(None, self.screen_dc);
            }
        }
    }

    pub struct ScreenCapturer {
        display: DisplayInfo,
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        duplication: Option<IDXGIOutputDuplication>,
        gdi: Option<GdiCapturer>,
        use_gdi: bool,
        staging: Option<ID3D11Texture2D>,
        staging_size: (u32, u32),
        staging_format: DXGI_FORMAT,
        color_space: DXGI_COLOR_SPACE_TYPE,
        checked_first_frame: bool,
        start: Instant,
        last_pts: u32,
    }

    impl ScreenCapturer {
        pub fn new(display_id: i32) -> Result<Self, CaptureError> {
            let targets = unsafe { enumerate_outputs()? };
            let target = targets
                .into_iter()
                .find(|t| t.display.id == display_id)
                .ok_or(CaptureError::DisplayNotFound(display_id))?;
            let (device, context) = create_device(&target.adapter)?;
            // Prefer DuplicateOutput1 with an explicit BGRA8 format list. Some Intel
            // drivers hand out an FP16 scRGB surface from DuplicateOutput even in SDR,
            // which cannot be read back correctly through BGRA8 staging. Asking for
            // BGRA8 explicitly makes the driver provide a readable SDR surface.
            let gdi = GdiCapturer::new(&target.display).ok();
            // Prefer DuplicateOutput1 with an explicit BGRA8 list. Some Intel drivers
            // return an FP16 scRGB surface from DuplicateOutput even in SDR; asking for
            // BGRA8 avoids unreadable CPU copies.
            let duplication = unsafe {
                let preferred = target
                    .output
                    .cast::<IDXGIOutput5>()
                    .ok()
                    .and_then(|output5| {
                        output5
                            .DuplicateOutput1(&device, 0, &[DXGI_FORMAT_B8G8R8A8_UNORM])
                            .ok()
                    });
                preferred.or_else(|| target.output.DuplicateOutput(&device).ok())
            };
            if duplication.is_none() && gdi.is_none() {
                return Err(CaptureError::Backend(
                    "neither DXGI duplication nor GDI capture is available".into(),
                ));
            }
            let force_gdi = std::env::var_os("MESHDESK_CAPTURE_GDI").is_some();
            let use_gdi = gdi.is_some() && (duplication.is_none() || force_gdi);
            let color_space = unsafe {
                target
                    .output
                    .cast::<IDXGIOutput6>()
                    .ok()
                    .and_then(|output| output.GetDesc1().ok())
                    .map(|desc| desc.ColorSpace)
                    .unwrap_or(DXGI_COLOR_SPACE_TYPE(0))
            };
            Ok(Self {
                display: target.display,
                device,
                context,
                duplication,
                gdi,
                use_gdi,
                staging: None,
                staging_size: (0, 0),
                staging_format: DXGI_FORMAT_B8G8R8A8_UNORM,
                color_space,
                checked_first_frame: false,
                start: Instant::now(),
                last_pts: 0,
            })
        }

        pub fn display(&self) -> &DisplayInfo {
            &self.display
        }

        pub fn capture(&mut self) -> Result<Option<CapturedFrame>, CaptureError> {
            if self.use_gdi {
                if let Some(gdi) = self.gdi.as_mut() {
                    return gdi.capture();
                }
            }
            let Some(duplication) = self.duplication.clone() else {
                self.use_gdi = true;
                if let Some(gdi) = self.gdi.as_mut() {
                    return gdi.capture();
                }
                return Err(CaptureError::Backend("no capture backend available".into()));
            };
            unsafe {
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut resource: Option<IDXGIResource> = None;
                match duplication.AcquireNextFrame(60, &mut info, &mut resource) {
                    Ok(()) => {}
                    Err(err) if err.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                    Err(err) => {
                        // ACCESS_LOST is not recoverable by switching to GDI:
                        // the duplication object itself is invalid (session or
                        // display change), so surface it instead of hiding it
                        // behind the GDI fallback.
                        if err.code() == DXGI_ERROR_ACCESS_LOST {
                            return Err(CaptureError::Backend(
                                "desktop duplication access lost (session or display changed)"
                                    .into(),
                            ));
                        }
                        if let Some(gdi) = self.gdi.as_mut() {
                            self.use_gdi = true;
                            return gdi.capture();
                        }
                        return Err(CaptureError::Backend(err.to_string()));
                    }
                }
                if let Some(resource) = &resource {
                    if let Ok(texture) = resource.cast::<ID3D11Texture2D>() {
                        let mut desc = D3D11_TEXTURE2D_DESC::default();
                        texture.GetDesc(&mut desc);
                        if !matches!(
                            desc.Format,
                            DXGI_FORMAT_B8G8R8A8_UNORM
                                | DXGI_FORMAT_R8G8B8A8_UNORM
                                | DXGI_FORMAT_R10G10B10A2_UNORM
                                | DXGI_FORMAT_R16G16B16A16_FLOAT
                        ) {
                            let _ = duplication.ReleaseFrame();
                            if let Some(gdi) = self.gdi.as_mut() {
                                self.use_gdi = true;
                                return gdi.capture();
                            }
                        }
                    }
                }
                let grabbed = self.grab(resource);
                let _ = duplication.ReleaseFrame();
                if !self.checked_first_frame {
                    self.checked_first_frame = true;
                    if matches!(&grabbed, Ok(Some(frame)) if frame_is_black(&frame.bgra)) {
                        if let Some(gdi) = self.gdi.as_mut() {
                            self.use_gdi = true;
                            return gdi.capture();
                        }
                    }
                }
                grabbed
            }
        }

        unsafe fn grab(
            &mut self,
            resource: Option<IDXGIResource>,
        ) -> Result<Option<CapturedFrame>, CaptureError> {
            unsafe {
                let Some(resource) = resource else {
                    return Ok(None);
                };
                let texture: ID3D11Texture2D = resource
                    .cast()
                    .map_err(|e| CaptureError::Backend(format!("ID3D11Texture2D: {e}")))?;
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                texture.GetDesc(&mut desc);
                if desc.Width == 0 || desc.Height == 0 {
                    return Ok(None);
                }
                if self.staging.is_none()
                    || self.staging_size != (desc.Width, desc.Height)
                    || self.staging_format != desc.Format
                {
                    let staging_desc = D3D11_TEXTURE2D_DESC {
                        Width: desc.Width,
                        Height: desc.Height,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: desc.Format,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_STAGING,
                        BindFlags: 0,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        MiscFlags: 0,
                    };
                    let mut staging: Option<ID3D11Texture2D> = None;
                    self.device
                        .CreateTexture2D(&staging_desc, None, Some(&mut staging))
                        .map_err(|e| CaptureError::Backend(format!("CreateTexture2D: {e}")))?;
                    self.staging = staging;
                    self.staging_size = (desc.Width, desc.Height);
                    self.staging_format = desc.Format;
                }
                let staging = self
                    .staging
                    .as_ref()
                    .ok_or_else(|| CaptureError::Backend("staging missing".into()))?;
                self.context.CopyResource(staging, &texture);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                self.context
                    .Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                    .map_err(|e| CaptureError::Backend(format!("Map: {e}")))?;
                let width = desc.Width as usize;
                let height = desc.Height as usize;
                let row_pitch = mapped.RowPitch as usize;
                let mut bgra = if mapped.pData.is_null() {
                    vec![0u8; width * height * 4]
                } else {
                    let src =
                        std::slice::from_raw_parts(mapped.pData as *const u8, row_pitch * height);
                    convert_to_bgra8(desc.Format, self.color_space, src, row_pitch, width, height)
                };
                self.context.Unmap(staging, 0);

                composite_cursor(&mut bgra, width, height, &self.display);

                let elapsed = self.start.elapsed().as_millis() as u32;
                let pts = elapsed.max(self.last_pts);
                self.last_pts = pts;

                Ok(Some(CapturedFrame {
                    display: self.display.clone(),
                    width: desc.Width,
                    height: desc.Height,
                    stride: width * 4,
                    bgra,
                    pts_ms: pts,
                }))
            }
        }
    }

    /// DXGI desktop duplication excludes the hardware cursor; composite a small
    /// arrow so the controller can see it.
    pub fn composite_cursor(bgra: &mut [u8], width: usize, height: usize, display: &DisplayInfo) {
        if let Some((cx, cy)) = current_cursor(display) {
            if cx as usize >= width || cy as usize >= height {
                return;
            }
            draw_arrow(bgra, width, height, cx as f32, cy as f32);
        }
    }

    fn point_in_poly(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
        let mut inside = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (xi, yi) = poly[i];
            let (xj, yj) = poly[j];
            if ((yi > py) != (yj > py))
                && (px < (xj - xi) * (py - yi) / (yj - yi + f32::EPSILON) + xi)
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    fn segment_distance(px: f32, py: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len2 = dx * dx + dy * dy;
        let t = if len2 <= f32::EPSILON {
            0.0
        } else {
            (((px - a.0) * dx + (py - a.1) * dy) / len2).clamp(0.0, 1.0)
        };
        let ox = px - (a.0 + t * dx);
        let oy = py - (a.1 + t * dy);
        (ox * ox + oy * oy).sqrt()
    }

    fn draw_arrow(bgra: &mut [u8], width: usize, height: usize, x: f32, y: f32) {
        const S: f32 = 1.55;
        let poly = [
            (0.0, 0.0),
            (0.0, 18.0),
            (4.7, 14.0),
            (7.6, 21.0),
            (10.4, 19.7),
            (7.6, 13.0),
            (13.4, 13.0),
        ]
        .map(|(px, py)| (px * S, py * S));

        let min_x = x.floor() as i32 - 2;
        let max_x = (x + 22.0).ceil() as i32 + 2;
        let min_y = y.floor() as i32 - 2;
        let max_y = (y + 35.0).ceil() as i32 + 2;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let fx = px as f32 - x;
                let fy = py as f32 - y;
                if !point_in_poly(fx, fy, &poly) {
                    continue;
                }
                let mut edge = f32::MAX;
                for i in 0..poly.len() {
                    let a = poly[i];
                    let b = poly[(i + 1) % poly.len()];
                    edge = edge.min(segment_distance(fx, fy, a, b));
                }
                let black = edge < 1.15;
                if px < 0 || py < 0 || px as usize >= width || py as usize >= height {
                    continue;
                }
                let idx = (py as usize * width + px as usize) * 4;
                let (b, g, r) = if black { (0, 0, 0) } else { (255, 255, 255) };
                bgra[idx] = b;
                bgra[idx + 1] = g;
                bgra[idx + 2] = r;
                bgra[idx + 3] = 255;
            }
        }
    }
}

#[cfg(windows)]
pub use win::{list_displays, ScreenCapturer};

#[cfg(not(windows))]
pub fn list_displays() -> Result<Vec<DisplayInfo>, CaptureError> {
    Err(CaptureError::Unsupported)
}

#[cfg(not(windows))]
pub struct ScreenCapturer {
    display: DisplayInfo,
}

#[cfg(not(windows))]
impl ScreenCapturer {
    pub fn new(_display_id: i32) -> Result<Self, CaptureError> {
        Err(CaptureError::Unsupported)
    }

    pub fn display(&self) -> &DisplayInfo {
        &self.display
    }

    pub fn capture(&mut self) -> Result<Option<CapturedFrame>, CaptureError> {
        Err(CaptureError::Unsupported)
    }
}
