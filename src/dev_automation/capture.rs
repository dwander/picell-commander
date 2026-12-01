//! 창 캡처·식별의 OS 경계 (규칙 12 — 호출부는 cfg 를 모른다). picell-gpui 에서 가져왔다.
//!
//! 캡처는 **창이 다른 창 뒤에 가려져 있어도** 되어야 한다 — 그래야 사용자가 작업 중인 화면을
//! 가로채지 않는다. 화면 복사(`CopyFromScreen` 류)는 맨 앞 창만 찍으므로 쓰지 않는다.
//!
//! ⚠ 캡처는 **UI 스레드가 아닌 곳**(자동화 서버 스레드)에서 부른다. Windows `PrintWindow` 는 대상
//! 창에 메시지를 보내는데, UI 스레드에서 자기 창에 부르면 창 프로시저가 `cx.update` 안에서
//! 재진입해 GPUI 의 RefCell 이 이중 대여로 죽는다.

/// 스레드 사이로 넘길 수 있게 정수로 든 네이티브 창 핸들 (Windows = HWND, macOS = windowNumber).
#[derive(Debug, Clone, Copy)]
pub struct NativeWindow(isize);

impl NativeWindow {
    pub fn raw(self) -> isize {
        self.0
    }
}

pub use imp::{native_window, save_client_png, window_title};

#[cfg(target_os = "windows")]
mod imp {
    use super::NativeWindow;
    use std::ffi::c_void;
    use std::path::Path;

    use gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowTextW};

    /// 클라이언트 영역만 (타이틀바는 GPUI 가 클라이언트 영역에 직접 그리므로 포함된다).
    const PW_CLIENTONLY: u32 = 0x1;
    /// DWM 이 합성한 결과를 달라는 플래그 — DirectComposition 스왑체인(GPUI)은 이게 없으면 검게 나온다.
    const PW_RENDERFULLCONTENT: u32 = 0x2;
    const TITLE_CAPACITY: usize = 512;

    // `Win32_Storage_Xps` 피처 하나 때문에 windows 크레이트를 다시 빌드하면 gpui 까지 통째로
    // 재컴파일된다 — 함수 하나라 직접 선언한다.
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: *mut c_void, hdc: *mut c_void, flags: u32) -> i32;
    }

    pub fn native_window(window: &Window) -> Option<NativeWindow> {
        // `Window` 고유의 `window_handle()`(GPUI 핸들)과 이름이 겹쳐 트레이트 경로로 부른다.
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(NativeWindow(handle.hwnd.get())),
            _ => None,
        }
    }

    /// GPUI Windows 백엔드는 `Window::window_title` 을 구현하지 않아(빈 문자열) OS 에서 읽는다.
    pub fn window_title(window: &Window) -> String {
        let Some(native) = native_window(window) else {
            return String::new();
        };
        let mut buf = [0u16; TITLE_CAPACITY];
        let len = unsafe { GetWindowTextW(hwnd(native), &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    fn hwnd(native: NativeWindow) -> HWND {
        HWND(native.raw() as *mut c_void)
    }

    /// 창 클라이언트 영역을 PNG 로 저장하고 (가로, 세로) 물리 픽셀 크기를 돌려준다.
    pub fn save_client_png(native: NativeWindow, path: &Path) -> Result<(u32, u32), String> {
        let (width, height, mut rgba) = capture_bgra(hwnd(native))?;
        let (pixels, _) = rgba.as_chunks_mut::<4>();
        for px in pixels {
            px.swap(0, 2);
            // GDI 비트맵의 알파는 의미가 없다(대개 0) — 그대로 두면 PNG 가 투명하게 나온다.
            px[3] = u8::MAX;
        }
        let image = image::RgbaImage::from_raw(width, height, rgba).ok_or("캡처 버퍼 크기가 맞지 않는다")?;
        image.save(path).map_err(|e| format!("PNG 저장 실패: {e}"))?;
        Ok((width, height))
    }

    fn capture_bgra(hwnd: HWND) -> Result<(u32, u32, Vec<u8>), String> {
        let mut rect = RECT::default();
        unsafe { GetClientRect(hwnd, &mut rect) }.map_err(|e| format!("창 크기 조회 실패: {e}"))?;
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 {
            return Err("창이 최소화돼 있거나 크기가 0 이다 — 최소화된 창은 찍을 수 없다".into());
        }
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let previous = SelectObject(mem, bitmap.into());
            let printed = PrintWindow(hwnd.0, mem.0, PW_CLIENTONLY | PW_RENDERFULLCONTENT) != 0;

            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    // 음수 = 위에서 아래로 (PNG 와 같은 행 순서)
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut buf = vec![0u8; w as usize * h as usize * 4];
            // DC 에 선택된 비트맵은 GetDIBits 대상이 될 수 없으므로 먼저 떼어 낸다.
            SelectObject(mem, previous);
            let lines =
                GetDIBits(mem, bitmap, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);

            if !printed {
                return Err("PrintWindow 실패".into());
            }
            if lines != h {
                return Err(format!("비트맵 읽기 실패 ({lines}/{h}줄)"));
            }
            Ok((w as u32, h as u32, buf))
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::NativeWindow;
    use std::path::Path;
    use std::process::Command;

    use gpui::Window;
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// 시스템 캡처 도구 — 창 번호로 찍으면 **가려진 창도** 합성 결과 그대로 나온다.
    const SCREENCAPTURE: &str = "/usr/sbin/screencapture";

    /// 창 번호는 NSWindow 에서만 얻을 수 있어 메인 스레드에서 부른다 (driver 의 `with_window` 안).
    pub fn native_window(window: &Window) -> Option<NativeWindow> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw() else {
            return None;
        };
        let view = handle.ns_view.as_ptr().cast::<AnyObject>();
        unsafe {
            let ns_window: *mut AnyObject = msg_send![view, window];
            if ns_window.is_null() {
                return None;
            }
            let number: isize = msg_send![ns_window, windowNumber];
            Some(NativeWindow(number))
        }
    }

    pub fn window_title(window: &Window) -> String {
        window.window_title()
    }

    /// 창 전체를 PNG 로 저장하고 (가로, 세로) 물리 픽셀 크기를 돌려준다. 앱 창은 투명
    /// 타이틀바 + 전체 크기 콘텐츠 뷰라 창 전체 = 클라이언트 영역이다.
    /// ⚠ 화면 기록 권한이 필요하다 — 권한은 앱을 띄운 터미널/편집기에 붙는다.
    pub fn save_client_png(native: NativeWindow, path: &Path) -> Result<(u32, u32), String> {
        // -x 셔터음 끔 · -o 창 그림자 제외 · -l 창 번호
        let output = Command::new(SCREENCAPTURE)
            .args(["-x", "-o", "-t", "png"])
            .arg(format!("-l{}", native.raw()))
            .arg(path)
            .output()
            .map_err(|e| format!("screencapture 실행 실패: {e}"))?;
        if !output.status.success() {
            let reason = String::from_utf8_lossy(&output.stderr);
            return Err(format!("screencapture 실패: {}", reason.trim()));
        }
        // 권한이 없으면 성공 코드로 끝나면서 파일을 안 만들기도 한다 — 크기를 읽어 확인한다.
        image::image_dimensions(path).map_err(|_| {
            "캡처 파일이 없다 — 시스템 설정 → 개인정보 보호 → 화면 기록에서 이 터미널을 허용할 것".to_string()
        })
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod imp {
    use super::NativeWindow;
    use std::path::Path;

    use gpui::Window;

    pub fn native_window(_window: &Window) -> Option<NativeWindow> {
        None
    }

    pub fn window_title(window: &Window) -> String {
        window.window_title()
    }

    pub fn save_client_png(_native: NativeWindow, _path: &Path) -> Result<(u32, u32), String> {
        Err("이 OS 에서는 자동화 스크린샷을 아직 지원하지 않는다".into())
    }
}
