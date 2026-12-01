//! 자동화 명령이 연 창이 **사용자가 쓰던 창의 포커스를 뺏지 못하게** 한다 (OS 경계, 규칙 12). picell-gpui 에서 가져왔다.
//!
//! 자동화 인스턴스의 첫 창은 포커스 없이 뜨지만, 명령으로 탭을 떼어 내 새 창을 열거나 다른 창으로 옮기면 그 창은
//! 앱 코드대로 포커스를 요청한다(`WindowOptions::focus`·`activate_window`). 사용자가 잠시 손을 놓고 있으면 OS 가
//! 그 요청을 들어줘서, 사용자가 이어 치는 키가 테스트 창으로 들어간다. 창을 여는 곳을 전부 고치는 대신 여기서
//! 한 번에 막는다: **명령 실행 중에** 우리 창이 포그라운드가 되면 직전의 다른 앱 창으로 즉시 돌려준다.
//! 명령이 없을 때 사용자가 직접 테스트 창으로 온 것은 그대로 둔다.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// 명령이 끝난 뒤에도 이만큼은 지킨다 — 창을 여는 일이 명령 응답 뒤 한두 프레임 늦게 끝나기도 한다.
const GRACE: Duration = Duration::from_millis(1500);

static START: OnceLock<Instant> = OnceLock::new();
/// 이 시각(START 기준 ms)까지 지킨다.
static ARMED_UNTIL_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// 명령 시작·끝에 부른다 — 지금부터 [`GRACE`] 동안 포커스를 지킨다.
pub fn arm() {
    ARMED_UNTIL_MS.store(now_ms() + GRACE.as_millis() as u64, Ordering::Relaxed);
}

fn armed() -> bool {
    now_ms() <= ARMED_UNTIL_MS.load(Ordering::Relaxed)
}

pub use imp::install;

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicIsize, Ordering};

    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
    };

    const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
    /// 콜백을 설치한 스레드의 메시지 루프로 받는다 (다른 프로세스에 DLL 을 넣지 않는다).
    const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
    /// `GetAsyncKeyState` 의 "지금 눌려 있음" 비트.
    const KEY_DOWN_BIT: i16 = i16::MIN;
    /// 마우스 단추 가상 키 (VK_LBUTTON · VK_RBUTTON · VK_MBUTTON).
    const MOUSE_BUTTON_KEYS: [i32; 3] = [0x01, 0x02, 0x04];

    type WinEventProc = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, i32, i32, u32, u32);

    // `Win32_UI_Accessibility`·`Win32_UI_Input_KeyboardAndMouse` 피처 하나 때문에 windows 크레이트(와 gpui)를
    // 다시 빌드하지 않도록 직접 선언한다 (capture.rs 의 PrintWindow 와 같은 이유).
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWinEventHook(
            event_min: u32,
            event_max: u32,
            module: *mut c_void,
            callback: WinEventProc,
            process: u32,
            thread: u32,
            flags: u32,
        ) -> *mut c_void;
        fn GetAsyncKeyState(key: i32) -> i16;
    }

    /// 마지막으로 포그라운드였던 **다른 프로세스의** 창 — 돌려줄 곳.
    static LAST_OTHER: AtomicIsize = AtomicIsize::new(0);

    /// UI 스레드에서 한 번 — 이 스레드의 메시지 루프가 콜백을 배달한다. 훅은 프로세스 수명 동안 둔다.
    pub fn install() {
        remember_if_other(unsafe { GetForegroundWindow() });
        unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                std::ptr::null_mut(),
                on_foreground,
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
        }
    }

    fn is_ours(hwnd: HWND) -> bool {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        pid == std::process::id()
    }

    fn remember_if_other(hwnd: HWND) {
        if !hwnd.is_invalid() && !is_ours(hwnd) {
            LAST_OTHER.store(hwnd.0 as isize, Ordering::Relaxed);
        }
    }

    /// 사용자가 테스트 창을 **직접 클릭해서** 온 것이면 마우스 버튼이 눌려 있다.
    fn user_clicking() -> bool {
        MOUSE_BUTTON_KEYS.iter().any(|&vk| unsafe { GetAsyncKeyState(vk) } & KEY_DOWN_BIT != 0)
    }

    // ⚠ GPUI 상태를 절대 건드리지 않는다 — GPUI 의 메시지 펌프 안에서 불린다.
    unsafe extern "system" fn on_foreground(
        _hook: *mut c_void,
        _event: u32,
        hwnd: *mut c_void,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        let hwnd = HWND(hwnd);
        if hwnd.is_invalid() {
            return;
        }
        if !is_ours(hwnd) {
            remember_if_other(hwnd);
            return;
        }
        if !super::armed() || user_clicking() {
            return;
        }
        let previous = HWND(LAST_OTHER.load(Ordering::Relaxed) as *mut c_void);
        // 지금은 우리가 포그라운드라 OS 가 넘겨주기를 허락한다.
        if !previous.is_invalid() && unsafe { IsWindow(Some(previous)) }.as_bool() {
            let _ = unsafe { SetForegroundWindow(previous) };
        }
    }
}

/// macOS 는 창이 아니라 **앱** 단위로 활성화된다 — 우리 앱이 활성화되면 직전 앱을 다시 활성화한다.
#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::NonNull;
    use std::sync::atomic::{AtomicI32, Ordering};

    use block2::RcBlock;
    use objc2_app_kit::{
        NSApplicationActivationOptions, NSEvent, NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey,
        NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::NSNotification;

    /// 아직 기억한 앱이 없음.
    const NO_PID: i32 = 0;

    /// 마지막으로 활성화됐던 **다른 앱**의 pid — 돌려줄 곳.
    static LAST_OTHER: AtomicI32 = AtomicI32::new(NO_PID);

    /// 메인 스레드에서 한 번. 옵저버는 프로세스 수명 동안 둔다.
    pub fn install() {
        let workspace = NSWorkspace::sharedWorkspace();
        if let Some(front) = workspace.frontmostApplication() {
            remember_if_other(&front);
        }
        let block = RcBlock::new(|note: NonNull<NSNotification>| {
            // SAFETY: AppKit 이 배달 중인 살아 있는 알림이다.
            on_activate(unsafe { note.as_ref() });
        });
        // queue = None → 알림을 올린 스레드(메인)에서 바로 부른다.
        // SAFETY: 알림 이름은 AppKit 상수, 블록은 'static 캡처 없음.
        let observer = unsafe {
            workspace.notificationCenter().addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
                None,
                &block,
            )
        };
        // 해제하면 구독이 끊긴다 — 일부러 남긴다.
        std::mem::forget(observer);
    }

    fn remember_if_other(app: &NSRunningApplication) {
        let pid = app.processIdentifier();
        if pid > NO_PID && pid as u32 != std::process::id() {
            LAST_OTHER.store(pid, Ordering::Relaxed);
        }
    }

    // ⚠ GPUI 상태를 절대 건드리지 않는다 — AppKit 알림 배달 중에 불린다.
    fn on_activate(note: &NSNotification) {
        let Some(info) = note.userInfo() else { return };
        // SAFETY: 이 알림의 userInfo 값은 NSRunningApplication 이다 (AppKit 문서).
        let Some(app) = (unsafe { info.objectForKey(NSWorkspaceApplicationKey) }) else {
            return;
        };
        let Ok(app) = app.downcast::<NSRunningApplication>() else { return };
        if app.processIdentifier() as u32 != std::process::id() {
            remember_if_other(&app);
            return;
        }
        // 사용자가 테스트 창을 **직접 클릭해서** 온 것이면 마우스 버튼이 눌려 있다.
        if !super::armed() || NSEvent::pressedMouseButtons() != 0 {
            return;
        }
        let pid = LAST_OTHER.load(Ordering::Relaxed);
        if let Some(previous) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
            previous.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod imp {
    pub fn install() {}
}
