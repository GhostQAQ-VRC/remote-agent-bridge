use md_capture::DisplayInfo;

#[derive(Debug, thiserror::Error)]
pub enum InputError {
    #[error("input injection is not supported on this platform")]
    Unsupported,
    #[error("SendInput failed")]
    Injection,
}

#[cfg(windows)]
mod win {
    use super::{DisplayInfo, InputError};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE,
        MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
        MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    pub struct InputInjector {
        last_buttons: u32,
    }

    impl Default for InputInjector {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InputInjector {
        pub fn new() -> Self {
            Self { last_buttons: 0 }
        }

        pub fn mouse(
            &mut self,
            display: &DisplayInfo,
            x: i32,
            y: i32,
            buttons: u32,
            wheel: i32,
        ) -> Result<(), InputError> {
            let (nx, ny) = absolute(display, x, y);
            self.send_mouse(nx, ny, 0, 0)?;

            let changed = buttons ^ self.last_buttons;
            for (bit, down_flag, up_flag) in [
                (1u32, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
                (2u32, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
                (4u32, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
            ] {
                if changed & bit != 0 {
                    let flag = if buttons & bit != 0 {
                        down_flag
                    } else {
                        up_flag
                    };
                    self.send_mouse(nx, ny, flag.0, 0)?;
                }
            }
            self.last_buttons = buttons;

            if wheel != 0 {
                self.send_mouse(nx, ny, MOUSEEVENTF_WHEEL.0, wheel as u32)?;
            }
            Ok(())
        }

        pub fn key(&self, down: bool, scancode: u32, extended: bool) -> Result<(), InputError> {
            let mut flags = KEYEVENTF_SCANCODE.0;
            if extended {
                flags |= KEYEVENTF_EXTENDEDKEY.0;
            }
            if !down {
                flags |= KEYEVENTF_KEYUP.0;
            }
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
                        wScan: scancode as u16,
                        dwFlags: KEYBD_EVENT_FLAGS(flags),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            send(input)
        }

        pub fn text(&self, text: &str) -> Result<(), InputError> {
            for unit in text.encode_utf16() {
                for up in [false, true] {
                    let mut flags = KEYEVENTF_UNICODE.0;
                    if up {
                        flags |= KEYEVENTF_KEYUP.0;
                    }
                    let input = INPUT {
                        r#type: INPUT_KEYBOARD,
                        Anonymous: INPUT_0 {
                            ki: KEYBDINPUT {
                                wVk: VIRTUAL_KEY(0),
                                wScan: unit,
                                dwFlags: KEYBD_EVENT_FLAGS(flags),
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    };
                    send(input)?;
                }
            }
            Ok(())
        }

        pub fn reset(&mut self) {
            if self.last_buttons != 0 {
                // Release buttons in place: do not move the host cursor to a corner.
                for flag in [
                    MOUSEEVENTF_LEFTUP.0,
                    MOUSEEVENTF_RIGHTUP.0,
                    MOUSEEVENTF_MIDDLEUP.0,
                ] {
                    let input = INPUT {
                        r#type: INPUT_MOUSE,
                        Anonymous: INPUT_0 {
                            mi: MOUSEINPUT {
                                dx: 0,
                                dy: 0,
                                mouseData: 0,
                                dwFlags: MOUSE_EVENT_FLAGS(flag),
                                time: 0,
                                dwExtraInfo: 0,
                            },
                        },
                    };
                    let _ = send(input);
                }
                self.last_buttons = 0;
            }
        }

        fn send_mouse(
            &self,
            nx: i32,
            ny: i32,
            extra_flags: u32,
            mouse_data: u32,
        ) -> Result<(), InputError> {
            let flags = MOUSEEVENTF_MOVE.0
                | MOUSEEVENTF_ABSOLUTE.0
                | MOUSEEVENTF_VIRTUALDESK.0
                | extra_flags;
            let input = INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dx: nx,
                        dy: ny,
                        mouseData: mouse_data,
                        dwFlags: MOUSE_EVENT_FLAGS(flags),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            };
            send(input)
        }
    }

    fn send(input: INPUT) -> Result<(), InputError> {
        let sent = unsafe { SendInput(&[input], std::mem::size_of::<INPUT>() as i32) };
        if sent == 1 {
            Ok(())
        } else {
            Err(InputError::Injection)
        }
    }

    /// Map display-local pixels to the 0..65535 virtual-desktop coordinate space.
    fn absolute(display: &DisplayInfo, x: i32, y: i32) -> (i32, i32) {
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(2);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(2);
            let sx = display.x + x - vx;
            let sy = display.y + y - vy;
            let nx = ((sx as f64) * 65535.0 / (vw - 1) as f64).round() as i32;
            let ny = ((sy as f64) * 65535.0 / (vh - 1) as f64).round() as i32;
            (nx.clamp(0, 65535), ny.clamp(0, 65535))
        }
    }
}

#[cfg(windows)]
pub use win::InputInjector;

#[cfg(not(windows))]
pub struct InputInjector;

#[cfg(not(windows))]
impl InputInjector {
    pub fn new() -> Self {
        Self
    }

    pub fn mouse(
        &mut self,
        _display: &DisplayInfo,
        _x: i32,
        _y: i32,
        _buttons: u32,
        _wheel: i32,
    ) -> Result<(), InputError> {
        Err(InputError::Unsupported)
    }

    pub fn key(&self, _down: bool, _scancode: u32, _extended: bool) -> Result<(), InputError> {
        Err(InputError::Unsupported)
    }

    pub fn text(&self, _text: &str) -> Result<(), InputError> {
        Err(InputError::Unsupported)
    }

    pub fn reset(&mut self) {}
}

#[cfg(not(windows))]
impl Default for InputInjector {
    fn default() -> Self {
        Self::new()
    }
}
