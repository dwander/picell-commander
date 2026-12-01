//! 자동화 명령 한 줄 → [`Command`] 파서 (순수 로직 — 창·렌더 의존 없음, 규칙 7).
//!
//! 좌표는 전부 **`shot` 이 찍는 PNG 의 픽셀 좌표**(창 클라이언트 영역 기준 물리 픽셀)다.
//! 스크린샷에서 읽은 값을 그대로 넣으면 되고, 논리 픽셀 환산은 드라이버가 창 배율로 한다.
//! 창 밖 좌표(음수·창 크기 넘는 값)도 된다 — 탭을 창 밖으로 끌어내는 시험에 쓴다.
//!
//! ```text
//! ping | windows | target <main|제목 일부|id>
//! move X Y            down X Y [left|right|middle]     up X Y [left|right|middle]
//! click X Y [left|right|middle] [double|triple] [ctrl|shift|alt|cmd 조합 예: ctrl-shift]
//! drag X1 Y1 X2 Y2 [단계수] [right|middle] [수정자]
//! sdrag X1 Y1 X2 Y2 [단계수]   화면 공간 좌표(`windows` 의 x·y 와 같은 좌표계)로 끈다 — 걸음마다 창의 지금 자리로
//!                             바꿔 넣으므로, 끌리는 창이 커서를 따라 움직이는 탭 하나짜리 창 끌기도 된다
//! scroll X Y up|down|left|right [칸수] [수정자]
//! key <조합>...       예: key ctrl-shift-p · key escape · key a b c   (GPUI Keystroke 문법, secondary- 도 된다)
//! hold <조합> <ms>    키를 누른 채 유지 (OS 키 반복처럼 is_held 반복 이벤트를 보낸다)
//! type <텍스트>       줄 끝까지 그대로 입력 (공백 포함)
//! wait [프레임수]     그만큼 프레임이 그려질 때까지 대기
//! cursor on|off       가상 커서 표시
//! shot [--no-cursor] <경로>   가려진 창도 찍는다 (클라이언트 영역 PNG). 가상 커서는 화살표·클릭
//!                             링만 남기고(키 표시 제외), --no-cursor 면 그것도 뺀다
//! ```

use std::path::PathBuf;

use gpui::{Keystroke, Modifiers, MouseButton, OperatingSystem};

/// 휠을 굴리는 방향.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Ping,
    Windows,
    Target(String),
    Move { x: f32, y: f32 },
    Down { x: f32, y: f32, button: MouseButton },
    Up { x: f32, y: f32, button: MouseButton },
    Click { x: f32, y: f32, button: MouseButton, count: usize, modifiers: Modifiers },
    Drag {
        from: (f32, f32),
        to: (f32, f32),
        steps: usize,
        button: MouseButton,
        modifiers: Modifiers,
        /// 좌표가 화면 공간인가(`sdrag`) — 아니면 창 클라이언트 픽셀.
        screen: bool,
    },
    Scroll { x: f32, y: f32, dir: ScrollDir, notches: usize, modifiers: Modifiers },
    Keys(Vec<Keystroke>),
    Hold { keystroke: Keystroke, ms: u64 },
    Type(String),
    Wait { frames: usize },
    Cursor(bool),
    Shot { path: PathBuf, cursor: bool },
}

/// 드래그 기본 단계 수 — 한 번에 건너뛰면 드래그 시작 임계값을 넘는 순간을 못 보는 위젯이 있다.
const DEFAULT_DRAG_STEPS: usize = 8;
/// `wait` 기본 프레임 수 — 직전 변경이 한 번 그려진 뒤까지.
pub const DEFAULT_WAIT_FRAMES: usize = 2;
/// 폭주 방지 상한 — 오타 하나로 몇 분씩 붙잡히지 않게.
const MAX_STEPS: usize = 500;
const MAX_HOLD_MS: u64 = 30_000;

/// 키 조합의 `secondary-`(Windows Ctrl, macOS ⌘)를 풀 때 쓰는 이 OS (규칙 12).
pub const HOST_OS: OperatingSystem = cfg_select! {
    target_os = "macos" => OperatingSystem::Mac,
    target_os = "windows" => OperatingSystem::Windows,
    _ => OperatingSystem::Linux,
};

pub fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let args: Vec<&str> = rest.split_whitespace().collect();
    match verb.to_ascii_lowercase().as_str() {
        "ping" => Ok(Command::Ping),
        "windows" => Ok(Command::Windows),
        "target" => non_empty(rest, "target <main|제목 일부|id>").map(|t| Command::Target(t.into())),
        "move" => {
            let (x, y) = coords(&args, 0)?;
            no_extra(&args, 2)?;
            Ok(Command::Move { x, y })
        }
        "down" | "up" => {
            let (x, y) = coords(&args, 0)?;
            let opts = Options::parse(&args[2..])?;
            opts.only_button()?;
            let button = opts.button;
            Ok(if verb.eq_ignore_ascii_case("down") {
                Command::Down { x, y, button }
            } else {
                Command::Up { x, y, button }
            })
        }
        "click" => {
            let (x, y) = coords(&args, 0)?;
            let opts = Options::parse(&args[2..])?;
            if opts.number.is_some() {
                return Err("click 에는 숫자 옵션이 없다".into());
            }
            Ok(Command::Click { x, y, button: opts.button, count: opts.count, modifiers: opts.modifiers })
        }
        "drag" | "sdrag" => {
            let (x1, y1) = coords(&args, 0)?;
            let (x2, y2) = coords(&args, 2)?;
            let opts = Options::parse(&args[4..])?;
            if opts.count != 1 {
                return Err("drag 에는 double 옵션이 없다".into());
            }
            Ok(Command::Drag {
                from: (x1, y1),
                to: (x2, y2),
                steps: opts.number.unwrap_or(DEFAULT_DRAG_STEPS).clamp(1, MAX_STEPS),
                button: opts.button,
                modifiers: opts.modifiers,
                screen: verb.eq_ignore_ascii_case("sdrag"),
            })
        }
        "scroll" => {
            const USAGE: &str = "scroll X Y up|down|left|right [칸수] [수정자]";
            let (x, y) = coords(&args, 0)?;
            // 방향은 위치 인수다 — left/right 가 버튼 이름과 겹쳐 순서 무관 옵션으로는 못 받는다.
            let dir = match args.get(2).map(|d| d.to_ascii_lowercase()).as_deref() {
                Some("up") => ScrollDir::Up,
                Some("down") => ScrollDir::Down,
                Some("left") => ScrollDir::Left,
                Some("right") => ScrollDir::Right,
                _ => return Err(USAGE.into()),
            };
            let opts = Options::parse(&args[3..])?;
            if opts.count != 1 || opts.button != MouseButton::Left {
                return Err(USAGE.into());
            }
            Ok(Command::Scroll {
                x,
                y,
                dir,
                notches: opts.number.unwrap_or(1).clamp(1, MAX_STEPS),
                modifiers: opts.modifiers,
            })
        }
        "key" | "keys" => {
            if args.is_empty() {
                return Err("key <조합>... (예: ctrl-shift-p, escape)".into());
            }
            args.iter().map(|chord| keystroke(chord)).collect::<Result<_, _>>().map(Command::Keys)
        }
        "hold" => {
            let [chord, ms] = args[..] else {
                return Err("hold <조합> <ms>".into());
            };
            let ms: u64 = ms.parse().map_err(|_| format!("시간(ms)이 숫자가 아니다: {ms}"))?;
            Ok(Command::Hold { keystroke: keystroke(chord)?, ms: ms.min(MAX_HOLD_MS) })
        }
        // 입력 텍스트는 공백까지 그대로 — 앞 구분 공백 하나만 뗀다.
        "type" => {
            let after = &line[verb.len()..];
            let text = after.chars().next().filter(|c| c.is_whitespace()).map_or("", |c| &after[c.len_utf8()..]);
            non_empty(text, "type <텍스트>").map(|t| Command::Type(t.into()))
        }
        "wait" => {
            let frames = match args[..] {
                [] => DEFAULT_WAIT_FRAMES,
                [n] => n.parse().map_err(|_| format!("프레임 수가 숫자가 아니다: {n}"))?,
                _ => return Err("wait [프레임수]".into()),
            };
            Ok(Command::Wait { frames: frames.clamp(1, MAX_STEPS) })
        }
        "cursor" => match args[..] {
            ["on"] => Ok(Command::Cursor(true)),
            ["off"] => Ok(Command::Cursor(false)),
            _ => Err("cursor on|off".into()),
        },
        "shot" => {
            let (cursor, path) = match rest.strip_prefix("--no-cursor") {
                Some(path) => (false, path.trim()),
                None => (true, rest),
            };
            non_empty(path, "shot [--no-cursor] <경로>").map(|p| Command::Shot { path: PathBuf::from(p), cursor })
        }
        "" => Err("빈 명령".into()),
        other => Err(format!("모르는 명령: {other}")),
    }
}

fn non_empty<'a>(s: &'a str, usage: &str) -> Result<&'a str, String> {
    if s.is_empty() { Err(usage.to_string()) } else { Ok(s) }
}

fn coords(args: &[&str], at: usize) -> Result<(f32, f32), String> {
    let num = |i: usize| -> Result<f32, String> {
        let s = args.get(at + i).ok_or("좌표 X Y 가 필요하다")?;
        s.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("좌표가 숫자가 아니다: {s}"))
    };
    Ok((num(0)?, num(1)?))
}

fn no_extra(args: &[&str], expected: usize) -> Result<(), String> {
    match args.get(expected) {
        Some(extra) => Err(format!("알 수 없는 인수: {extra}")),
        None => Ok(()),
    }
}

/// GPUI 키 조합 문법 그대로(`ctrl-shift-p`). 대문자 한 글자는 GPUI 가 shift+소문자로 바꾼다.
fn keystroke(chord: &str) -> Result<Keystroke, String> {
    Keystroke::parse_with_os(chord, HOST_OS).map_err(|e| e.to_string())
}

/// 좌표 뒤에 붙는 순서 무관 옵션 — 버튼 / 클릭 횟수 / 숫자 하나 / 수정자 조합.
#[derive(Debug)]
struct Options {
    button: MouseButton,
    count: usize,
    number: Option<usize>,
    modifiers: Modifiers,
}

impl Options {
    fn parse(tokens: &[&str]) -> Result<Self, String> {
        let mut opts = Options { button: MouseButton::Left, count: 1, number: None, modifiers: Modifiers::default() };
        for token in tokens {
            let t = token.to_ascii_lowercase();
            match t.as_str() {
                "left" => opts.button = MouseButton::Left,
                "right" => opts.button = MouseButton::Right,
                "middle" => opts.button = MouseButton::Middle,
                "double" => opts.count = 2,
                "triple" => opts.count = 3,
                _ => {
                    if let Ok(n) = t.parse::<usize>() {
                        opts.number = Some(n);
                    } else if let Some(m) = modifiers(&t) {
                        opts.modifiers = m;
                    } else {
                        return Err(format!("알 수 없는 옵션: {token}"));
                    }
                }
            }
        }
        Ok(opts)
    }

    fn only_button(&self) -> Result<(), String> {
        if self.count != 1 || self.number.is_some() {
            return Err("down/up 에는 버튼만 줄 수 있다".into());
        }
        if self.modifiers != Modifiers::default() {
            return Err("down/up 에는 수정자를 줄 수 없다 (click·drag 를 쓸 것)".into());
        }
        Ok(())
    }
}

/// `ctrl-shift` 같은 **수정자만의** 조합. 수정자가 아닌 조각이 섞이면 `None`.
fn modifiers(token: &str) -> Option<Modifiers> {
    let mut m = Modifiers::default();
    for part in token.split('-') {
        match part {
            "ctrl" | "control" => m.control = true,
            "alt" | "option" => m.alt = true,
            "shift" => m.shift = true,
            "cmd" | "super" | "win" | "platform" => m.platform = true,
            "fn" | "function" => m.function = true,
            // 앱 단축키의 "보조 수정자" — Windows Ctrl, macOS ⌘ (규칙 12).
            "secondary" => match HOST_OS {
                OperatingSystem::Mac => m.platform = true,
                _ => m.control = true,
            },
            _ => return None,
        }
    }
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_options_are_order_free() {
        let cmd = parse("click 10 20.5 ctrl-shift right double").unwrap();
        let Command::Click { x, y, button, count, modifiers } = cmd else {
            panic!("{cmd:?}");
        };
        assert_eq!((x, y, button, count), (10.0, 20.5, MouseButton::Right, 2));
        assert!(modifiers.control && modifiers.shift && !modifiers.alt);
    }

    #[test]
    fn drag_accepts_points_outside_the_window() {
        let Command::Drag { from, to, steps, screen, .. } = parse("drag 400 24 -300 500 20").unwrap() else { panic!() };
        assert_eq!((from, to, steps, screen), ((400.0, 24.0), (-300.0, 500.0), 20, false));
        let Command::Drag { screen, .. } = parse("sdrag 1 2 3 4").unwrap() else { panic!() };
        assert!(screen);
    }

    #[test]
    fn scroll_direction_is_positional() {
        let Command::Scroll { dir, notches, modifiers, .. } = parse("scroll 1 2 down 3 ctrl").unwrap() else {
            panic!();
        };
        assert_eq!((dir, notches), (ScrollDir::Down, 3));
        assert!(modifiers.control);
        let Command::Scroll { dir, .. } = parse("scroll 1 2 right").unwrap() else { panic!() };
        assert_eq!(dir, ScrollDir::Right);
        assert!(parse("scroll 1 2").is_err());
        assert!(parse("scroll 1 2 down right").is_err());
    }

    #[test]
    fn type_keeps_inner_spaces() {
        assert_eq!(parse("type  a  b ").unwrap(), Command::Type(" a  b".into()));
        assert!(parse("type").is_err());
    }

    #[test]
    fn shot_path_may_contain_spaces() {
        assert_eq!(
            parse("shot --no-cursor C:\\my shots\\a.png").unwrap(),
            Command::Shot { path: PathBuf::from("C:\\my shots\\a.png"), cursor: false }
        );
        assert!(parse("shot").is_err());
    }

    #[test]
    fn keys_use_gpui_syntax() {
        let Command::Keys(keys) = parse("key ctrl-shift-p escape P").unwrap() else { panic!() };
        assert_eq!(keys[0].key, "p");
        assert!(keys[0].modifiers.control && keys[0].modifiers.shift);
        assert_eq!(keys[1].key, "escape");
        assert!(keys[2].modifiers.shift && keys[2].key == "p");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("click 1").is_err());
        assert!(parse("click 1 2 banana").is_err());
        assert!(parse("down 1 2 ctrl").is_err());
        assert!(parse("hold escape").is_err());
        // 브라우저가 localhost 로 보내는 요청 줄 — 서버 인증 전에 끊기지만 파서도 받지 않는다.
        assert!(parse("GET / HTTP/1.1").is_err());
    }
}
