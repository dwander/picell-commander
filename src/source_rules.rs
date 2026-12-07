//! 소스 규칙 검사 — CLAUDE.md 의 코딩 규칙 중 **글자로 판정할 수 있는 것**을 `cargo test` 가 지킨다.
//! (`../picell-gpui/src/source_rules.rs` 에서 가져와 이 앱의 탭 시스템 관문을 더했다.)
//!
//! 규칙이 글로만 있으면 리뷰가 diff 만 보는 사이 같은 실수가 되풀이된다. 여기 적힌 규칙은 어기면 테스트가 실패하고,
//! 커밋 관문(`scripts/precommit.ps1`·`.sh`)이 커밋을 막는다.
//!
//! **허용 수는 줄어들기만 한다(래칫).** 정말 예외여야 하는 자리는 허용 목록에 파일별 개수로 넣되 **이유를 주석으로**
//! 단다. 고쳐서 개수가 줄면 그것도 실패시켜 허용 수를 낮추게 한다 — 그래야 목록이 실제와 어긋나지 않는다.
//! 관문 함수 자신이 사는 파일은 허용 목록이 아니라 `applies` 에서 뺀다.
//!
//! 주석 줄은 보지 않는다(규칙을 설명하는 문서가 걸리지 않게). 문자열 안의 `//` 이후는 잘려 놓칠 수 있다 — 드물다.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `src/` 아래 모든 `.rs` — 이 파일은 뺀다(규칙 패턴이 위반으로 잡힌다).
fn rust_sources() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && path.file_name().is_some_and(|n| n != "source_rules.rs")
            {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&src_root(), &mut files);
    files.sort();
    files
}

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// 검사 규칙 하나.
struct Rule {
    /// 실패 메시지에 나오는 이름.
    name: &'static str,
    /// 근거 규칙과 고치는 법 — 실패하면 그대로 보인다.
    fix: &'static str,
    /// 위반 패턴 (주석을 걷은 파일 전체에 건다 — `(?s)` 로 여러 줄도 된다).
    pattern: &'static str,
    /// 검사하는 파일인가 (`src/` 기준 `/` 경로).
    applies: fn(&str) -> bool,
    /// 예외 — (파일, 허용 수). 줄어들기만 한다.
    allowed: &'static [(&'static str, usize)],
}

/// 탭 시스템 — 탭줄·끌기·타이틀바.
fn tab_system(path: &str) -> bool {
    path.starts_with("tabs/") || path == "ui/title_bar.rs"
}

const RULES: &[Rule] = &[
    // ── 코딩 규칙 ──
    Rule {
        name: "색 리터럴",
        fix: "규칙 1 — 색은 테마 변수(`cx.theme()`)로. 새 색은 theme.rs 팔레트에만 둔다",
        // `Hsla { .. }` 은 구조체 리터럴 자리만(대입·인자·줄 첫머리·return) — `-> Hsla {` 함수 본문은 아니다.
        pattern: r"(?m)\b(?:rgb|rgba|hsla)\(\s*(?:0x|\d)|(?:^|[=(,{]|\breturn)\s*Hsla\s*\{",
        applies: |path| path != "theme.rs",
        // 자동화 가상 커서의 파랑·흰 채움 — 테마와 무관한 "누가 조작 중인가" 표지(개발 빌드 전용).
        allowed: &[("dev_automation/cursor.rs", 2)],
    },
    Rule {
        name: "글자 크기 직접 지정",
        fix: "규칙 2 — `.text_size(..)` 대신 `.text_xs()`·`.text_sm()`·`.text_base()`·`.text_lg()`, 더 작은 단계는 \
              `.text_2xs()`(theme::TextSizeExt). 새 단계는 theme.rs 에만 더한다",
        pattern: r"\.text_size\(",
        // 글자 크기 단계를 정의하는 곳 — 색 리터럴이 팔레트(theme.rs)에만 사는 것과 같다.
        applies: |path| path != "theme.rs",
        allowed: &[],
    },
    Rule {
        name: "글자만 있는 ghost 버튼",
        fix: "규칙 13 — 글자 버튼은 `.outline()` 등 테두리·바탕이 있는 변형으로. ghost 는 아이콘 버튼에만",
        pattern: r"(?s)\.ghost\(\)[^;{}]{0,160}?\.label\(",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "액센트로 면 채우기",
        fix: "규칙 17 — 선택·강조를 `.bg(theme.primary)` 로 칠하지 않는다. 점·선 같은 작은 지시자만 예외(허용 목록에 이유와 함께)",
        pattern: r"\.bg\([^)]*\bprimary\)|\bprimary\.opacity\(",
        applies: |_| true,
        // 초점 판 지시선 — 경로 머리 위 끝의 굵은 선(규칙 17 의 선 지시자 예외).
        allowed: &[("ui/workbench/file_pane.rs", 1)],
    },
    Rule {
        name: "한쪽 테두리로 구분선",
        fix: "규칙 22 — 면을 나누는 선은 `ui::divider::Divider`(탭 하이라이트와 연동되는 겹선)로 긋는다",
        pattern: r"\.border_[tblrxy]_",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "런타임 cfg!(target_os)",
        fix: "규칙 12 — OS 분기는 `#[cfg(target_os)]` 로 façade(platform/) 뒤에, 값 하나면 `cfg_select!` 상수로 — 이름은 \
              OS 가 아니라 할 수 있는 일로(`chrome::DRAWS_WINDOW_CONTROLS` 처럼). 런타임 `cfg!` 는 호출부에 OS 가 샌다",
        pattern: r"cfg!\(\s*(?:not\(\s*)?target_os",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "allow(dead_code·unused)",
        fix: "규칙 12 — `#[expect(dead_code, reason = \"…\")]` 로(한쪽 OS 전용이면 `cfg_attr(not(target_os = \"…\"), expect(..))`). \
              allow 는 쓰이게 된 뒤에도 남아 죽은 코드를 가린다",
        pattern: r"\ballow\([^)]*\b(?:dead_code|unused)\b",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "글꼴 이름 리터럴",
        fix: "규칙 12 — 글꼴은 테마(`cx.theme().font_family`)로. 한 OS 의 글꼴 이름은 다른 OS 에 없다",
        pattern: r#""(?:Consolas|Menlo|Monaco|SF Mono|Segoe UI|Malgun Gothic|Apple SD Gothic Neo|Courier New)""#,
        applies: |path| path != "theme.rs",
        allowed: &[],
    },
    Rule {
        name: "window.refresh()",
        fix: "gpui-fast — `window.refresh()` 는 창을 통째로 다시 빌드한다. 바뀐 뷰를 `cx.notify()`, 모든 창이면 `cx.refresh_windows()`",
        pattern: r"\bwindow\.refresh\(\)",
        applies: |_| true,
        allowed: &[],
    },
    // ── 규칙 20: 새 Rust 표현 ──
    Rule {
        name: "strip_prefix(..).unwrap_or(같은 값)",
        fix: "규칙 20 — `s.trim_prefix(p)`·`trim_suffix(p)`(1.100)",
        pattern: r#"\.strip_(?:prefix|suffix)\((?:'[^']*'|"[^"]*"|[^()'"])*\)\s*\.unwrap_or\("#,
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "strip_prefix 와 strip_suffix 잇기",
        fix: "규칙 20 — `s.strip_circumfix(앞, 뒤)`(1.98)",
        pattern: r#"\.strip_prefix\((?:'[^']*'|"[^"]*"|[^()'"])*\)\s*\.and_then\(\|\w+\|\s*\w+\.strip_suffix\(|\.strip_suffix\((?:'[^']*'|"[^"]*"|[^()'"])*\)\s*\.and_then\(\|\w+\|\s*\w+\.strip_prefix\("#,
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "as_os_str().is_empty()",
        fix: "규칙 20 — `path.is_empty()`(1.98)",
        pattern: r"\.as_os_str\(\)\.is_empty\(\)",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "thread_local Cell 의 with(set(get))",
        fix: "규칙 20 — `KEY.update(|v| …)`(1.99)",
        pattern: r"\.with\(\|\w+\|\s*\w+\.set\(\w+\.get\(\)",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "assert!(matches!(..))",
        fix: "규칙 20 — `std::assert_matches!(값, 패턴)`(1.96) — 실패하면 값을 찍는다",
        pattern: r"assert!\(\s*matches!\(",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "키 문자열에 secondary-",
        fix: "`KeyBinding::new` 는 `secondary-` 를 받지 않는다(키맵 파일 읽기 전용) — 앱이 시작하자마자 패닉한다. \
              OS 마다 갈리는 키는 `cfg_select!` 상수로(`app::commands` 선례)",
        pattern: r#""secondary-"#,
        // 자동화 채널의 `key` 명령은 OS 를 알려 주며 풀어서(`parse_with_os`) 받는다.
        applies: |path| !path.starts_with("dev_automation/"),
        allowed: &[],
    },
    // ── 탭 시스템·창 관문 (CLAUDE.md "탭 시스템") ──
    Rule {
        name: "OS API 를 façade 밖에서",
        fix: "규칙 12 — Win32·AppKit·창 핸들은 platform/ 의 façade 뒤에만. 필요한 일을 platform 에 함수로 더한다",
        pattern: r"\bwindows::Win32\b|\bobjc2::|\braw_window_handle::",
        // 자동화 채널(개발 빌드 전용)의 캡처·포커스 가드는 그 자체가 OS 경계 모듈이다 — 앱 코드가 쓰는 façade 와 섞지 않는다.
        applies: |path| !(path.starts_with("platform/") || matches!(path, "dev_automation/capture.rs" | "dev_automation/focus_guard.rs")),
        allowed: &[],
    },
    Rule {
        name: "창을 직접 열기",
        fix: "관문 — 탭 창은 `app::open_window(Option<Placement>)` 로만 연다(모니터 고르기·정확한 자리·창 명부 등록). \
              고스트처럼 탭 창이 아닌 특수 창은 자기 모듈에서 열고 applies 에서 뺀다",
        pattern: r"\.open_window\(",
        applies: |path| !matches!(path, "app/mod.rs" | "tabs/ghost.rs"),
        allowed: &[],
    },
    Rule {
        name: "창 옮기기에 set_bounds",
        fix: "관문 — `platform::move_window(window, 화면 공간 원점, cx)`. GPUI `set_bounds` 는 Windows 에서 위 테두리만큼(4px) \
              어긋나고 배율이 다른 모니터에서 좌표가 맞지 않는다",
        pattern: r"\.set_bounds(?:_with_frame)?\(",
        applies: |path| !path.starts_with("platform/"),
        allowed: &[],
    },
    Rule {
        name: "창 원점을 직접 읽기",
        fix: "관문 — 창 사이 위치는 화면 공간으로 견준다: `platform::to_screen(window, 점)`. `bounds().origin` 은 Windows 에서 \
              창마다 배율로 나눈 값이라 다른 창과 견줄 수 없다",
        pattern: r"\.bounds\(\)\s*\.origin",
        applies: |path| !path.starts_with("platform/"),
        allowed: &[],
    },
    Rule {
        name: "GPUI window_stack",
        fix: "관문 — 겹친 창 순서는 `tabs::hosts::front_to_back`. GPUI `window_stack` 은 Windows 에서 비어 있다",
        pattern: r"\bwindow_stack\(",
        applies: |_| true,
        allowed: &[],
    },
    Rule {
        name: "탭에 GPUI 끌어 놓기",
        fix: "탭 시스템 — 탭 끌기는 `tabs::drag` 가 화면 공간으로 직접 판정한다. GPUI `on_drag`/`on_drop` 은 누른 창 안에서만 \
              돌아 창을 넘지 못한다",
        pattern: r"\.on_drag(?:_move)?\(|\.on_drop\(",
        applies: tab_system,
        allowed: &[],
    },
];

/// 주석을 걷은 소스 — 줄 주석(`//`, `///`, `//!`)을 문자열 밖에서만 자른다. 줄 수는 그대로 둔다.
fn strip_line_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut in_string = false;
        let mut escaped = false;
        let mut cut = line.len();
        let bytes = line.as_bytes();
        for (i, &b) in bytes.iter().enumerate() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
            } else if b == b'"' {
                in_string = true;
            } else if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                cut = i;
                break;
            }
        }
        out.push_str(&line[..cut]);
        out.push('\n');
    }
    out
}

/// `src/` 기준 `/` 경로.
fn relative(path: &Path) -> String {
    path.strip_prefix(src_root()).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

#[test]
fn source_follows_mechanical_rules() {
    let files: Vec<(String, String)> = rust_sources()
        .into_iter()
        .map(|path| (relative(&path), strip_line_comments(&std::fs::read_to_string(&path).unwrap())))
        .collect();
    assert!(files.len() > 15, "소스를 {}개밖에 못 찾음 — 경로 확인", files.len());

    let mut failures = Vec::new();
    for rule in RULES {
        let re = regex::Regex::new(rule.pattern).unwrap();
        let mut found: BTreeMap<&str, usize> = BTreeMap::new();
        for (path, text) in files.iter().filter(|(path, _)| (rule.applies)(path)) {
            let n = re.find_iter(text).count();
            if n > 0 {
                found.insert(path, n);
            }
        }
        let allowed: BTreeMap<&str, usize> = rule.allowed.iter().copied().collect();
        for (path, &n) in &found {
            let limit = allowed.get(path).copied().unwrap_or(0);
            if n > limit {
                failures.push(format!("[{}] {path}: {n}곳 (허용 {limit}) — {}", rule.name, rule.fix));
            }
        }
        for (path, &limit) in &allowed {
            let n = found.get(path).copied().unwrap_or(0);
            if n < limit {
                failures.push(format!(
                    "[{}] {path}: {n}곳으로 줄었다 — 허용 목록을 {n} 으로 낮춘다{}",
                    rule.name,
                    if n == 0 { "(0 이면 줄을 지운다)" } else { "" }
                ));
            }
        }
    }
    assert!(failures.is_empty(), "소스 규칙 위반 (src/source_rules.rs):\n{}", failures.join("\n"));
}

#[test]
fn comment_stripping_keeps_code_and_strings() {
    let text = "let a = rgb(0x1); // rgb(0x2)\n/// `rgb(0x3)`\nlet url = \"http://x\"; let b = 1;\n";
    let stripped = strip_line_comments(text);
    assert!(stripped.contains("rgb(0x1)"));
    assert!(!stripped.contains("rgb(0x2)") && !stripped.contains("rgb(0x3)"));
    assert!(stripped.contains("\"http://x\"; let b = 1;"), "문자열 안의 // 는 주석이 아니다");
}

#[test]
fn every_rule_pattern_compiles_and_catches_its_example() {
    // 규칙이 아무것도 못 잡는 패턴으로 망가지면 조용히 통과한다 — 대표 위반 한 줄씩은 잡아야 한다.
    let examples: &[(&str, &str)] = &[
        ("색 리터럴", ".bg(rgb(0x2e2e2e))"),
        ("런타임 cfg!(target_os)", "if cfg!(target_os = \"macos\") {}"),
        ("OS API 를 façade 밖에서", "use windows::Win32::Foundation::HWND;"),
        ("창 옮기기에 set_bounds", "window.set_bounds(b);"),
        ("창 원점을 직접 읽기", "let o = window.bounds().origin;"),
        ("탭에 GPUI 끌어 놓기", "div().on_drop(|_, _, _| {})"),
    ];
    for (name, example) in examples {
        let rule = RULES.iter().find(|r| r.name == *name).unwrap_or_else(|| panic!("규칙 없음: {name}"));
        let re = regex::Regex::new(rule.pattern).unwrap();
        assert!(re.is_match(example), "[{name}] 가 예시를 못 잡는다: {example}");
    }
}
