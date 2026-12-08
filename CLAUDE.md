# PiCell Commander — 개발 규칙

토탈 커맨더 · 윈도우 탐색기 · 맥 파인더를 엮은 파일 관리자. Rust + GPUI(`../gpui-fast` 포크) + GPUI Kit(`../gpui-component` 포크).
지금은 **UI 프로토타입** 단계다 — 커스텀 타이틀바, 크롬식 작업공간 탭, 창을 넘나드는 탭 끌기를 실제로 구현해 검증한다.
파일 목록은 목업이다. 사이드바는 실제 자리(즐겨찾기 폴더·드라이브·클라우드)를 보여 주고 누르면 초점 판이 그리로 간다(위치만 바뀐다).

코딩 규칙은 `../picell-gpui/CLAUDE.md` 에서 언어 무관 원칙과 GPUI 함정을 가져와 이 앱에 맞게 줄였다. 막히면 그 문서와
`../picell-gpui/docs/memory/` 를 먼저 본다 — GPUI 를 깊게 다뤄 온 기록이 거기 있다.

---

## 디자인 방향

- **창의적이고 현대적인 UI 를 추구한다.** 참고 앱(토탈 커맨더·탐색기·파인더·크롬)은 "어떻게 동작시키나" 의 레퍼런스이지
  "어떻게 보이게 하나" 의 레퍼런스가 아니다. "이 앱에서 가장 좋은 모습은 무엇인가" 를 먼저 묻는다.
- 자유로운 디자인을 하면서도 아래 코딩 규칙(테마 토큰, 하드코딩 금지)은 지킨다.

## 언어 및 소통

- 모든 대화와 커밋 메시지는 **한국어**.
- 잘못된 방향이면 적극적으로 말린다.
- 작업을 마친 답변 끝에 **확인하지 못한 것·남은 위험**을 한두 줄 붙인다 — 앱으로 돌려 보지 못한 UI, 반대 OS(교차 체크는
  타입만 본다), 배율 2.0, 실측 없는 성능. 다 확인했으면 붙이지 않는다.

## 작성 전 3초 체크

새 코드(상수·유틸·컴포넌트)를 쓰기 **직전**에:

1. **비슷한 게 이미 있나?** — `Grep`/`Glob` 으로 찾는다. 넓게 훑어야 하면 `Explore` 에이전트.
2. **색상/글자 크기인가?** — `cx.theme()` 토큰 / GPUI 텍스트 헬퍼. 인라인 리터럴 금지.
3. **의미 있는 숫자인가?** — `const` 로.
4. **크롬 치수인가?** — 타이틀바·탭줄 치수는 [`ui::chrome`](src/ui/chrome.rs)·[`tabs::layout`](src/tabs/layout.rs) 에만 (아래 "탭 시스템").

## 커밋 전 체크

- **기계 관문이 커밋을 막는다** — 클론마다 한 번 `git config core.hooksPath scripts/git-hooks`. 훅이
  [`scripts/precommit.ps1`](scripts/precommit.ps1)(맥은 `precommit.sh`)을 돌린다: 공백·줄바꿈(`git diff --cached --check`),
  코드가 바뀐 커밋이면 `cargo clippy --all-targets` 경고 0, `cargo test`(소스 규칙 [`src/source_rules.rs`](src/source_rules.rs) 포함),
  rustdoc 경고 0(깨진 문서 링크), **반대 OS 교차 체크**(Windows → `check-mac.ps1`, 맥 → `check-windows.sh`, 테스트 구성까지). 1분 안팎.
  **`--no-verify` 로 건너뛰지 않는다** — 막히면 고친다. 소스 규칙의 허용 목록은 **줄어들기만** 한다(새 예외는 이유 주석과 함께).
- 새 규칙·관문 함수를 CLAUDE.md 에 적을 때 글자로 판정되면 `source_rules.rs` 에도 더한다 — 글로만 있는 규칙은 되풀이된다.
- UI 동작이 바뀌었으면 **앱을 띄워 확인**하고(`/run-app` 격리 실행 — [앱 실행·검증](#앱-실행검증)) **사용자 확인을 받은 뒤** 커밋한다.
- **맥 확인은 OS 차이가 날 수 있는 변경에만** 요청한다 — `cfg(target_os)` 코드, 창 크롬·창 이동·클로킹, 마우스 캡처·끌기,
  HiDPI 배율, 단축키·IME, 경로. 요청·결과 주고받기는 `/handoff` 스킬([`.claude/skills/handoff`](.claude/skills/handoff/SKILL.md)) —
  맥은 이 폴더를 SMB 로(`/Volumes/projects/picell-commander`) 열어 같은 작업 트리를 보고, 양쪽 세션이 우편함 감시로 서로의 요청·결과를 받아 자동으로 이어 간다.
- **버그 수정 중에는 중간 커밋 금지** — 해결 확인 후 하나로.
- 같은 로직/UI 가 2곳 이상 복제되지 않았나(규칙 4·5), 순수 로직에 `Window`/렌더가 섞이지 않았나(규칙 7).
- `git diff --check` 로 공백·줄바꿈 사고 확인. 커밋 범위는 `git status --short`·`git diff --stat` 으로 본다.

## 커밋 메시지

```
<영역>/<타입>: <한국어 설명>

- 실제 변경
- 검증 내용
```

| 영역 | 대상 |
|---|---|
| `tabs` | 작업공간 탭·탭 끌기 (`src/tabs/`) |
| `titlebar` | 커스텀 타이틀바·창 조절 단추 |
| `ui` | 화면 조각(도구줄·사이드바·본문), 테마 |
| `app` | 앱 진입점, 창 열기·닫기, 창 루트 |
| `workspace` | 작업공간 모델 |
| `platform` | OS 별 façade (`src/platform/`) |
| `build` | Cargo.toml, 툴체인, 스크립트 |
| `docs` | 문서 |

타입: `feat` `fix` `refactor` `style` `perf` `docs` `chore`. `../gpui-fast` 수정 커밋은 `gpui:` 접두사, `../gpui-component` 는 이 형식.

---

## 코딩 규칙

### 규칙 1: 색상 하드코딩 금지
`rgb()`·`hsla()`·`rgba()` 인라인 리터럴 금지. `cx.theme()` 토큰을 쓰고, 새 색은 [`theme.rs`](src/theme.rs) 팔레트에만 둔다.
테마 토큰에서 파생(`.opacity(상수)`)은 된다.

### 규칙 2: 글자 크기 하드코딩 금지
`.text_xs()`·`.text_sm()`·`.text_base()`·`.text_lg()`, 그보다 작은 곁 정보는 `.text_2xs()`([`theme::TextSizeExt`](src/theme.rs)).
`.text_size(px(13.))` 금지 — 새 단계가 필요하면 theme.rs 에만 더한다.

### 규칙 3: 매직 넘버 금지
2회 이상 쓰거나 의미가 불명확한 숫자는 `const`. 자명한 레이아웃 값·Tailwind식 호출(`p_2()`)은 예외.

### 규칙 4·5: 중복 금지 — 2회째에 즉시 추출
같은 UI 조각·이벤트 처리·상태 시퀀스가 두 번째 나오면 그 자리에서 공통 함수로 뺀다. 차이는 매개변수로 흡수한다.
(선례: `ui::icon_button`, `ui::label_button` — 사이드바 설정과 명령 모음 새로 만들기, `tabs::tab_chip::TabChip` — 탭줄과 고스트가 같은 탭 그림을 쓴다, `drag::shown_active` — 탭줄과 본문이 같은 판정을 쓴다)

### 규칙 6: 파일 비대화
~500줄이면 분리 검토, ~800줄이면 분리. 한 파일에 public 뷰/타입 하나, 파일명 = 타입명 snake_case. 억지 분리는 하지 않는다.

### 규칙 7: UI · 상태 · 로직 분리
| 레이어 | 형태 | 예 |
|---|---|---|
| UI | `struct` + `Render` | `TabStrip`, `CommanderWindow` |
| 상태 | `Global`, 엔티티 | `WorkspaceStore`, `TabDrag`, `Places`, `Entity<TabList>`, `Entity<Panes>` |
| 로직 | 순수 모듈 (gpui 렌더 의존 없음) | `tabs::layout`, `tabs::tab_list`, `tabs::tween`, `tabs::shape`, `places::volume`, `ui::resize` |

순수 로직은 단위 테스트를 붙인다.

### 규칙 8: Global 은 도메인별로, 서로 직접 참조하지 않는다

### 규칙 9: 새 코드 전에 기존 코드 검색

### 규칙 10: 테마/스타일 중앙화 — 반복 스타일은 렌더 헬퍼로
본문 여백은 [`ui::GUTTER`](src/ui/mod.rs) 하나 — 감싸는 쪽(`CommanderWindow` 의 본문 칸)이 둘레와 사이에 한 번만 주고,
조각(도구줄·사이드바·작업대)은 바깥 여백을 갖지 않는다. 조각마다 여백을 두면 맞닿는 자리에서 두 배가 된다. 작업대 안의 칸
(명령 모음·판·패널·상태줄)은 여백 없이 우물 안 구분선 한 줄로만 나뉜다(규칙 22).

### 규칙 11: 설정/불변 구조체는 `..Default::default()` 갱신 문법

### 규칙 12: 크로스 OS — Windows·macOS 동시 지원 (강제)
- 플랫폼 분기는 `#[cfg(target_os = "…")]` 로만, **façade 뒤에** 둔다 — 호출부는 cfg 를 모른다(선례 [`platform`](src/platform/mod.rs) — `mod.rs` façade + OS 마다 한 파일).
- 값 하나가 OS 마다 갈리면 `cfg!(…)` 상수나 `cfg_select!` (선례 [`ui::chrome`](src/ui/chrome.rs)).
- 한쪽 OS 만 쓰는 의존성은 `Cargo.toml` 대상별 칸에 (`unused_dependencies = "deny"`).
- 한쪽 전용 코드의 `dead_code` 는 `expect(dead_code, reason = …)` 로 — `allow` 금지.
- `cargo check` 는 지금 OS 만 본다 → `scripts\check-mac.ps1`. 교차 체크 통과는 "맥에서 동작 확인" 이 아니다.

### 규칙 13: 버튼은 쉬는 동안에도 버튼으로 보인다
배경이나 테두리를 둔다. 바탕 없는 아이콘 단추는 관례적인 자리(타이틀바·도구줄 아이콘, 탭 닫기·[+])에만.

### 규칙 14: 아이콘은 앱 자체 에셋으로
`../lucide-icons/<name>.svg` → `assets/icons/` 복사 → [`AppIcon`](src/assets.rs) 에 변형 추가. Kit 포크에 앱 아이콘을 넣지 않는다.
Kit 기본 아이콘(`IconName::WindowClose` 등)은 그대로 쓴다. lucide 에 없는 것은 picell-gpui 의 앱 아이콘(lucide 결)을 가져온다(`eject`).
돋보기(`AppIcon::Search`)는 picell-gpui 의 손잡이 긴 모양(`search-long`) — lucide 돋보기는 손잡이가 짧아 검색으로 못 알아본다.

### 규칙 16: 줄바꿈은 LF — 파일을 통째로 다시 쓰지 않는다
부분 수정은 `Edit` 로. 스크립트로 고쳤으면 `git diff --stat` 으로 규모를 본다.

### 규칙 17: 액센트로 면을 채우지 않는다
선택·강조를 `.bg(theme.primary)` 로 칠하지 않는다. 점·선 같은 작은 지시자만 예외.

### 규칙 20: 새 Rust 표현 (툴체인 1.100)
`Vec::from_fn`, `x.toggle()`, `trim_prefix`, `map_or_default`, `cfg_select!`, 가드 안 `if let` 등 — 상세 표는 `../picell-gpui/CLAUDE.md` 규칙 20.

### 규칙 22: 구분선은 탭 하이라이트와 연동되는 겹선 — `Divider`
본문 면을 나누는 선(도구줄 아래, 사이드바 오른쪽 같은 자리)을 더할 땐 [`ui::divider::Divider`](src/ui/divider.rs) 로 긋는다 —
경계선 아래·오른쪽에 탭 윤곽과 같은 하이라이트가 붙는 겹선이고, 하이라이트는 탭의 것과 연동된다(`FRAME_EDGE.highlight` 를 끄면
같이 꺼진다). `.border_b_1()` 같은 한쪽 테두리로 긋지 않는다(소스 규칙). 우물(작업대 — [`ui::workbench`](src/ui/workbench/mod.rs))
안의 선은 `Divider::…().in_well()` — 하이라이트 없는 한 줄(`well_line`). 하이라이트는 본문 면 기준 색이라 우물에 맞지 않고,
본문 경계선 색(`border`)은 우물 위에서 거의 안 보인다. 입력칸(주소줄) 안의 선은 `.in_field()` — 입력칸 테두리 색(`input`) 한 줄.

---

## 탭 시스템 (이 앱의 핵심 — 바꾸기 전에 읽는다)

구조는 [`src/tabs/mod.rs`](src/tabs/mod.rs) 의 표. 지켜야 할 불변식:

- **크롬 치수는 상수로만 정한다.** 탭줄 자리는 창 폭과 전체화면 여부만으로 계산된다([`StripGeometry::for_window`](src/tabs/layout.rs),
  떠 있는 창은 `tabs::strip_geometry`) —
  다른 창에서 끄는 탭이 이 창 탭줄을 **그 창을 그리지 않고** 맞추기 때문이다. 타이틀바 요소 크기를 렌더에서 따로 재거나
  레이아웃 엔진(flex)에 맡기면 판정과 화면이 어긋난다. 새 요소를 타이틀바에 넣으면 [`ui::chrome`](src/ui/chrome.rs) 에 치수를 더하고
  `StripGeometry` 가 그 자리를 비키게 한다.
- **탭 끌기는 GPUI 의 `on_drag`/`on_drop` 을 쓰지 않는다.** 누른 창이 마우스를 붙잡아 다른 창엔 이벤트가 안 가므로,
  [`tabs::drag`](src/tabs/drag.rs) 가 화면 좌표로 모든 창([`tabs::hosts`](src/tabs/hosts.rs))의 탭줄을 직접 판정한다.
  누른 창의 탭줄이 창 단위 리스너(`window.on_mouse_event`)로 이동·뗌을 받는다.
- **탭 목록은 놓을 때(`commit`)만 바뀐다.** 끄는 동안은 미리보기(`TabDrag::preview`)만 — 그래서 Esc 로 언제든 되돌린다.
- **탭줄 위의 요소는 `occlude()`** — 안 그러면 뒤에 깔린 창 끌기 자리(`WindowControlArea::Drag`)가 잡혀 Windows 가 HTCAPTION 으로
  마우스를 가져간다. 빈 자리는 일부러 가리지 않는다(창 끌기·두 번 눌러 최대화).
- **창 감추기는 클로킹**([`platform::set_cloaked`](src/platform/mod.rs)) — 숨기거나 닫으면 마우스 캡처가 끊겨 끌기가 멈춘다.
- **창 사이 위치는 화면 공간으로 견준다**([`platform`](src/platform/mod.rs) 모듈 문서) — GPUI 창 좌표는 Windows 에서 창마다 배율로
  나눈 값이라 배율이 다른 모니터의 창끼리 견줄 수 없다. 커서·창 원점은 `platform::to_screen` 으로 옮기고, 그 창의 논리 px 로
  되돌릴 땐 그 창의 배율로 나눈다(`drag::StripHit::local`). GPUI 모니터 좌표도 모니터마다 "물리 px ÷ 그 배율" 이라 배율이 섞이면
  모니터끼리 겹친다 — 모니터는 OS 에 물리 px 로 묻는다(`platform::gpui_display_at`).
- **창을 옮길 땐 `platform::move_window`**, 새 창을 열 땐 `app::open_window(Some(Placement))` — GPUI `set_bounds` 는 위 테두리만큼(4px),
  창 열기 자리는 작업 공간 좌표라 작업 표시줄이 위·왼쪽이면 그만큼 어긋난다(`fit` 이 `platform::gpui_window_origin` 으로
  옮겨 넘기고, 연 뒤 `move_window` 로 한 번 더 맞춘다). 새 창은 놓은 자리(`Placement::anchor` = 커서)가 있는 모니터를 골라
  작업 영역 안으로 당겨 연다([`app::placement`](src/app/placement.rs)) — GPUI 는 가운데가 그 모니터 밖인 자리를 버리고 가운데에 기본
  크기로 연다. 창 왼쪽 위로 모니터를 고르면 경계 근처에 놓을 때 옆 모니터에 열린다. 탭으로 창을 끌 때는 옮기기 전에
  `platform::magnetize` 를 거친다(아래 "창 제어" 의 가장자리 자석).
- **macOS 는 앱이 옮긴 창을 AppKit 이 되민다** — 창이 두 디스플레이에 걸치면 WindowServer 이동 이벤트를 받은 AppKit 이 창을 원래 화면
  쪽에 다시 맞춘다(`_setFrame:fromAdjustmentToScreen:`). 탭 끌기로 모니터를 넘을 때 창·고스트가 튀며 깜빡였다. `platform::move_window`
  가 요청 직후(300ms) 그런 이동을 그 자리에서 되돌린다(macOS `hold`) — 창을 옮기는 다른 길을 만들지 않는다.
- **틀 경계 선**([`ui::frame_edge`](src/ui/frame_edge.rs) — 경계선·하이라이트, 어느 것을 긋는지는 디자인 변형으로 `FRAME_EDGE` 한
  곳에서 고른다. 사용자 설정이 아니다) — 본문 가장자리에서 틀 쪽으로 하이라이트 → 경계선 차례로 쌓인다. 타이틀바가 창 폭 전체에
  곧은 선을 먼저 긋고, 탭이 자기 몫을 그 위에 긋는다: 고른 탭은 외곽선을 선마다 틀 쪽으로 민 열린 경로(`shape::stroke_path`) — 양 끝이
  곧은 선 한가운데에 닿아 한 줄로 감싼다. 호버 탭은 바탕이 덮은 자리에 곧은 선을 다시 긋는다(`shape::base_line`). 두께는 둘 다
  `chrome::hairline_width`(물리 px 정수 — 구분선도 같은 굵기) — 벡터 경로는 레이아웃 길이처럼 물리 px 로 반올림되지 않아 따로 재면 이음매가 어긋난다.
- **탭이 많으면 크롬처럼 고르게 줄어든다** — 바닥 폭(`TAB_FLOOR_W`)까지, 좁으면 아이콘만(고른 탭은 닫기 단추만), 그래도 넘치면
  탭 자리 끝에서 자른다. [+] 단추와 창 끌기 자리·창 조절 단추는 늘 남는다.
- 끌기는 원래 창이 닫히면(`drag::window_closed`) 걷고, 원래 창이 활성을 잃으면(다른 앱 전환 — 마우스 캡처가 풀린다) 취소한다.
  화면에 안 보이는 창(최소화·다른 가상 데스크톱)의 탭줄은 판정에서 뺀다(`platform::is_on_screen`).
- 겹친 창의 위아래는 **최근 활성화 순서**로 본다 — GPUI `window_stack` 이 Windows 에서 비어 있다.
- 끌기 상태는 마우스가 움직일 때마다 알린다. **큰 뷰는 그걸 render 에서 읽지 않는다** — 필요한 작은 값만 관찰해 바뀔 때만
  다시 그린다(`CommanderWindow::sync_shown` 선례).

## 사이드바 자리 (드라이브·클라우드 — picell-gpui 에서 옮겼다)

목록은 [`places`](src/places/mod.rs)(앱 전역 `Places`), OS 에 묻는 일은 [`platform::volumes`](src/platform/volumes/mod.rs) façade.

- **클라우드는 지금 등록된 동기화 루트만** — Windows Cloud Files API(`StorageProviderSyncRootManager`), macOS File Provider
  (`~/Library/CloudStorage`)와 iCloud Drive. 서비스마다 알려진 폴더(`~/Dropbox`·`~/iCloudDrive`)가 있는지로 찾지 않는다 — 앱을
  지워도 사용자 파일이 든 폴더는 남아 지운 서비스가 계속 보인다(rustyfiles 의 문제). 클라우드 앱이 드라이브 문자로 붙인 볼륨
  (장치 제조사 CBFS — 네이버 MYBOX, 볼륨 이름 "Google Drive" + 저장 장치 설명 없는 가상 볼륨 — Google Drive)은 드라이브가
  아니라 클라우드 묶음에 둔다.
- **드라이브 종류는 버스로 가른다**(Windows IOCTL `BusType`, macOS DiskArbitration 프로토콜) — `DRIVE_REMOVABLE` 표시는 믿지 않는다.
  꺼내기 단추는 `VolumeKind::is_ejectable`(USB·SD·외장) 하나로 정한다.
- **네트워크 볼륨은 서버에 묻지 않는다** — 이름은 연결 표·마운트 표에서, 용량은 없다. 응답 없는 서버는 한 번에 수십 초를 막는다.
- **꺼내기는 장치를 꺼낸다**(Windows `CM_Request_Device_EjectW` 에 디스크의 부모 노드, macOS `diskutil eject`). ⚠ Windows 는
  veto 버퍼를 꼭 넘긴다 — NULL 이면 PnP 가 메시지 경로로 가 백그라운드 호출이 실패한다. 막힌(veto) 실패는 15초까지 다시 해 본다.
- 목록은 2초마다 백그라운드에서 다시 읽고 **바뀌었을 때만** 전역을 쓴다 — 용량은 보이는 만큼만 견준다(`Space` 의 `PartialEq`).

## 창 제어 (picell-gpui 에서 옮겼다)

- **창 배치 기억** — [`app::window_memory`](src/app/window_memory.rs). 기억은 하나, **맨 앞 창**(`hosts::is_front`)의 배치만 적는다.
  "모니터 uuid + 그 모니터 왼쪽 위에서의 거리(논리 px)" 로 적어 모니터 배열·배율이 바뀌어도 같은 자리를 가리키고, 그 모니터가 없거나
  작아졌으면 주 모니터 가운데·작업 영역 안으로 연다. 창이 멎고 0.5초 뒤와 앱을 끝낼 때 쓴다(`App::on_app_quit` — `Context` 판은
  Windows 에서 안 돈다). 자리: [`data_dir`](src/data_dir.rs) 의 `window.json` — 자동화 인스턴스는 격리 폴더라 사용자 배치를 안 건드린다.
- 창 모드 배치는 **실제 화면 자리**를 잰다(GPUI `window_bounds` 는 Windows 에서 복원 자리라 스냅한 창이면 붙이기 전 자리다).
  최대화는 GPUI 복원 자리를 화면 공간으로 옮겨 적고(`platform::restore_on_screen`), 열 때는 `fit` 이 GPUI 좌표로 되돌려
  (`platform::gpui_window_origin`) `WindowBounds::Maximized` 로 연다 — 옮기지 않는다. **Windows GPUI 창 좌표는 작업 공간 좌표**다
  (주 모니터 작업 영역 왼쪽 위가 0,0 — 작업 표시줄이 위·왼쪽이면 화면 공간과 어긋난다). 또 GPUI 는 창 원점을 실제 내용보다
  아래 테두리 절반(100% 에서 4px) 아래로 셈한다 — 두 함수가 그만큼 옮겨, 창 모드로 잰 자리를 최대화의 복원 자리로 써도 맞는다. macOS 는 최대화로 열 모니터를 GPUI 에
  알려 줄 수 없어(주 모니터에 열린다) 복원 자리에 창 모드로 열고 옮긴 뒤 확대한다(`platform::maximize_moved` — 옮긴 직후의
  되밀기 붙잡기를 풀고 확대).
- **전체화면으로 끈 창은 다음에 그 화면에서 최대화로** 열린다 — 복원 자리는 창마다 들고 있는 들어가기 전 모습. 들어가기 전 모습을
  그대로 적으면 맥은 확대를 최대화로 보고하지 않아(`window_bounds` 가 늘 `Windowed`) 언제나 작은 창으로 돌아왔다(picell-gpui
  1c530505 와 같은 수정). 다른 모니터로 옮긴 창은 모니터가 위치 알림보다 늦게 바뀌므로 `observe_window_display` 에서도 잰다.
- **첫 창 크기** — 기억이 없으면 `Placement::initial`(작은 화면은 꽉, 큰 화면은 1440×900 상한·종횡비 1.7). 자동화는 늘 1180×760.
- **가장자리 자석** — 계산은 [`platform::magnet`](src/platform/magnet.rs)(순수). 보이는 틀(Windows DWM 테두리 포함)이 모니터·작업 영역
  변 16px 안이면 붙는다. Windows 타이틀바 끌기는 `WM_MOVING` 서브클래스(`platform::install_edge_magnet` — `open_window` 가 건다),
  탭으로 창을 끌 때는 `platform::magnetize`. macOS 는 OS 가 타이틀바 끌기를 붙여 주므로 탭 끌기만(메뉴 막대 아래가 위 끝).
- **단축키** — [`app::commands`](src/app/commands.rs): 전체화면 F11 / ⌃⌘F, 새 창 Ctrl+N / ⌘N(같은 크기로 28px 계단, 작업 영역을 넘으면
  그 축만 처음으로), ⌘Q 와 메뉴 막대(macOS). `KeyBinding::new` 는 `secondary-` 를 받지 않는다 — OS 별 상수로 쓴다(소스 규칙).
- **전체화면** — 탭줄은 신호등 자리를 비우지 않는다(`chrome::leading_inset`). 타이틀바를 두 번 누르면 나간다. Windows 는 GPUI 가
  비클라이언트 판정을 건너뛰어 캡션 단추가 죽으므로 [`ui::window_controls`](src/ui/window_controls.rs) 가 `on_click` 으로 처리한다
  (가운데 단추 = 전체화면 나가기).
- **Esc 길게 누르기** — [`app::esc_hold`](src/app/esc_hold.rs): 0.8초 누르면 전체화면 → 최대화 → 일반 창으로 한 칸. 짧은 Esc 는
  끄는 탭 되돌리기 그대로 — 그 누름은 계속 눌러도 길게 누르기로 세지 않는다(`EscHold::swallow`). 지연 태스크로 판정한다(macOS
  Esc 는 `is_held` 가 늘 false). 전체화면 전환은 끄는 탭을 먼저 걷는다.
- 창 제목은 "고른 작업공간 - PiCell Commander"(`CommanderWindow::sync_title`) — 작업 표시줄·Alt+Tab 에서 창을 가린다.
- ⚠ GPUI 는 최대화로 열기·`zoom_window` 를 `ShowWindowAsync(SW_MAXIMIZE/SW_RESTORE)` 로 한다 — **창을 활성화한다**. 격리 시험에서
  최대화를 건드리면 사용자 포커스를 가져간다. 전체화면 전환은 `SWP_NOACTIVATE` 라 괜찮다.

## GPUI 함정 (picell-gpui 에서 밟아 본 것 중 이 앱에 걸리는 것)

### 오버레이·입력
- **칸 크기 조절 끌기에 GPUI `on_drag` 를 쓰지 않는다** — GPUI 는 끄는 동안 마우스가 움직일 때마다 `window.refresh()` 로 창 전체를
  다시 빌드한다. 손잡이를 누르면 그 뷰가 "끄는 중" 으로 적고 끄는 동안만 창 단위 리스너를 단다([`ui::sash`](src/ui/sash.rs) — 탭줄과
  같은 길). 손잡이·리스너 캔버스는 절대 위치로 — 감싸는 칸을 두면 그 칸이 부모의 `gap` 한 칸을 먹는다.
- 백드롭은 `.occlude()` + 닫기는 `on_click`(`on_mouse_down` 금지 — press-through).
- `track_focus` 요소는 클릭 시 포커스를 가져간다. 포커스를 쥔 요소가 사라지면 단축키가 죽는다.
- Kit `Root` 는 dialog/notification 레이어를 자동으로 그리지 않는다 — 루트 뷰가 직접 마운트한다.
- 저수준 `on_key_down` 은 키맵 컨텍스트를 안 거친다 — 입력칸이 안 먹은 키가 버블한다.

### 엔티티·비동기
- 엔티티 lease 중(`cx.listener` 본문)에 **같은 엔티티**를 다시 update/read 하지 않는다 — 재진입 패닉.
- 이벤트를 받는 창은 이미 빌려 쓰는 중이라 `handle.update` 로 다시 열 수 없다 — 받은 `&mut Window` 를 쓴다(`drag::strip_hits`).
- 블로킹 OS 호출·셸 파일 작업은 `cx.update` 밖(백그라운드)에서 — 모달 루프가 메시지를 펌핑해 재진입한다.

### gpui-fast (Retained Mode)
- **바뀐 게 없는 뷰는 render 하지 않고 지난 프레임을 복사한다.** render 가 읽는 상태는 엔티티·글로벌에 둔다.
  `Rc<Cell>`·static·`Instant::now()` 는 추적되지 않는다 → 그런 걸 읽는 뷰는 직접 notify 하거나 `request_animation_frame`.
  (`Rc<Cell>` 은 **이벤트 처리기끼리만** 주고받는 값에 쓴다 — `TitleDragArmed` 선례)
- **그리는 중(render·prepaint·paint) 엔티티 update·`global_mut` 금지** — 값이 같아도 "바뀜" 으로 기록돼 재빌드 루프가 된다.
  전역은 읽어서 비교한 뒤 바뀔 때만 쓴다(`hosts::touch` 선례).
- **형제 요소에 같은 id 금지** — 조상 뷰까지 통째로 다시 빌드된다.
- **늘 붙어 있는 `deferred` 금지.**
- `.rounded()` + `.overflow_hidden()` 은 자식까지 그 곡선으로 자른다. 탭 헤일로는 몸통 밖으로 넘치므로 탭 부모는 자르지 않는다.
- **적은 길이는 배치 전에 물리 px 로 반올림된다(반은 버림)** — 150% 에서 `top(7)`+`h(33)` 은 10+49 = 59 dp 라 부모(40 → 60 dp)
  아래 끝에 1 dp 모자란다. 부모 변에 맞닿아야 하는 요소는 길이 대신 그 변에 붙인다(`bottom_0()` — 배치 뒤 모서리 반올림은 닫힌다,
  고른 탭 선례).
- 진단: `GPUI_VIEW_RETENTION=0`·`GPUI_SCROLL_LAYERS=0` 로 끄고 대조.

### 창 (Windows)
- 창 크기가 먼저 바뀌고 새 프레임이 뒤에 온다 — 내용을 따라 크기가 바뀌는 창은 `set_bounds_with_frame`(포크 API).
- draw 중 `cx.notify()` 는 버려진다 — 측정 canvas 에서 변화를 감지했으면 `window.on_next_frame` 으로 예약.

### 창 (macOS)
- GPUI 는 놓은 자리에 여는 창을 주 모니터에 연 뒤 옮긴다 — 숨긴 채 열고 옮긴 뒤 보인다(`platform::OPENS_ELSEWHERE_THEN_MOVES`).
- 내용 높이를 짝수로 열면 창이 1pt 커진다(760 → 761, 원인 미상 — 맥 세션 실측). 홀수는 그대로라 저장한 배치로 다시 열어도
  한 번만 커지고 멎는다. 크기를 정확히 견주는 시험은 1pt 를 봐준다.

---

## 포크 (`../gpui-fast`, `../gpui-component`)

- `../gpui-fast` 브랜치 `picell/patches` 는 **picell-gpui 와 같은 체크아웃**이다. 여기서 고친 것은 그 앱에도 들어간다 —
  패치는 덧붙이는 쪽으로, 기존 동작을 바꿀 땐 picell-gpui 가 그 길을 쓰는지 먼저 grep 한다. 패치 자리에 `[PiCell]` 주석.
- Kit 크레이트는 전부 `default-features = false, features = ["gpui-fast"]`.
- 이 앱이 기대는 포크 패치:
  | 패치 | 위치 | 이유 |
  |---|---|---|
  | `WindowKind::PopUp` 를 `WS_POPUP` 으로 | `gpui_windows/src/window.rs` | 스타일 0(`WS_OVERLAPPED`)이면 Windows 가 캡션 틀로 올려 DWM 이 둥근 모서리·테두리를 그린다 — 투명 고스트 창에 틀이 보였다 |
  | 타이틀바 없는 `PopUp` 을 `Borderless` 로 | `gpui_macos/src/window.rs` | `Titled` 패널이라 WindowServer 가 테두리·둥근 모서리를 그렸다(위 패치의 맥 짝, 맥 세션 실측) |
- 벤더 패치: `vendor/accesskit_macos`(`[patch.crates-io]`) — 창을 닫을 때 KVO 가 바꾼 isa 를 되돌려 터치바 Mac 에서
  `NSRangeException` 으로 죽던 것(picell-gpui 와 같은 패치, 맥에서 빈 창 합치기 때 실측). 사유는 그 폴더의 `README.picell.md`.
- 포크를 고치지 않고 앱에서 푼 것:
  - 디버그 빌드의 셰이더 런타임 컴파일(창 하나에 ~0.9초) → `Cargo.toml` 의 `[profile.dev.package.gpui_windows] debug-assertions = false`
  - `set_bounds` 의 4px 어긋남·창 열기 자리의 작업 영역 기준 → `platform::move_window`(Windows 창 틀을 재서 `SetWindowPos`,
    macOS `setFrameTopLeftPoint:`)
  - macOS GPUI 창·모니터 좌표가 화면마다 원점이 다른 것 → `platform` 이 NSWindow·NSScreen 프레임과 `NSEvent.mouseLocation` 을 직접 읽는다
  - Windows 에서 비어 있는 `window_stack` → `tabs::hosts` 가 활성화 순서를 센다

## 프로젝트 구조

```
src/
├── main.rs          앱 진입점
├── app/             창 열기·닫기(open_window = 창을 여는 유일한 길, placement = 모니터 맞추기·첫 창 크기·계단), 창 루트 뷰 CommanderWindow,
│                    commands(단축키·메뉴), window_memory(창 배치 기억), esc_hold(Esc 길게 누르기)
├── tabs/            작업공간 탭 — 탭줄·끌기·고스트 (mod.rs 의 표)
├── ui/              타이틀바·창 조절 단추, toolbar/(도구줄 — 이동 단추·주소줄·검색 막대), sidebar/(사이드바 — 자리 행·꺼내기 단추), 크롬 치수(chrome.rs), 틀 경계 선(frame_edge.rs),
│                    테마 토글(theme_switch.rs), 구분선(divider.rs — 규칙 22), 칸 크기 조절 손잡이(sash.rs)·계산(resize.rs)·
│                    너비·패널 열림 기억(layout_memory.rs — 사이드바·패널·열은 폭, 두 판은 나눔 몫만), 얇은 스크롤 막대(thin_scrollbar.rs),
│                    workbench/(작업대 — 명령 모음·두 판·오른쪽 패널(선반·미리보기)·상태줄을 한 우물에, mod.rs 의 표)
├── dev_automation/  개발용 자동화 채널 (디버그 빌드 전용 — 격리 실행 가상 입력·가상 커서·캡처)
├── workspace/       작업공간 모델·저장소 (Global) — 판 상태(두 판의 위치·고른 항목, 초점 판)는 작업공간마다 `Entity<Panes>`
│                    (자주 바뀌어 전역과 뗐다 — 읽는 도구줄·작업대만 다시 그린다)
├── places/          사이드바 자리 (Global `Places`) — 즐겨찾기 폴더·드라이브(종류·용량)·클라우드·리눅스, 2초마다 다시 읽기, 꺼내기 재시도
├── platform/        OS 별 façade — mod.rs(공통 함수) + windows.rs·macos.rs·other.rs (화면 공간 변환, 창 옮기기·클로킹, 화면에 보이는지,
│                    가장자리 자석) + magnet.rs(자석 계산) + volumes/(드라이브·클라우드·WSL 목록, 꺼내기 — 같은 façade 꼴)
├── data_dir.rs      앱 데이터 폴더 (창 배치·칸 너비 JSON 읽기·쓰기 — 자동화 인스턴스는 격리 폴더)
├── theme.rs         팔레트 → Kit 토큰
└── assets.rs        앱 아이콘 (assets/icons)
.claude/skills/handoff/   윈도우 ↔ 맥 확인 요청·결과 우편함 (/handoff, scripts/handoff.py)
.claude/skills/run-app/   격리 실행·가상 입력으로 앱 확인 (/run-app)
docs/todo.md              나중 작업 — 자리만 잡아 둔 단추(폴더 기록·명령 팔레트), 검색 거르기
scripts/
├── git-hooks/       pre-commit 훅 (core.hooksPath)
├── precommit.ps1    커밋 관문 (Windows) — precommit.sh 는 macOS 짝
├── check-mac.ps1    macOS 대상 교차 타입 체크 — check-windows.sh 는 macOS 에서 Windows 대상
├── cross-check/     교차 체크용 가짜 C 도구
├── launch.ps1·ctl.ps1   격리 실행 — 자동화 인스턴스 띄우기·가상 입력 (맥 .sh) — /run-app
└── drive.ps1        OS 경로 검증 드라이버 (창에 마우스·키 메시지 보내기, 캡처)
```

## 기술 스택·빌드

- Rust **1.100.0** (`../gpui-fast/rust-toolchain.toml` 과 맞춘다).
- GPUI `../gpui-fast/crates/{gpui, gpui_platform}`, Kit `../gpui-component/crates/{component, assets}` — path 의존.
- 디버그 빌드도 `gpui_windows` 는 미리 컴파일한 셰이더를 쓴다 → **Windows SDK 의 `fxc.exe` 필요**(SDK 가 있으면 자동으로 찾는다).
- 실행 파일 `target/debug/PicellCommander.exe`. 빌드가 "failed to remove file" 로 실패하면 앱이 떠 있는 것 — 내가 띄운 게 아니면 끄기 전에 묻는다.

## 앱 실행·검증

**기본은 격리 실행 — `/run-app` 스킬**([`.claude/skills/run-app`](.claude/skills/run-app/SKILL.md)). 디버그 빌드를 자동화 인스턴스로
띄우고(`scripts/launch.ps1`, 맥 `launch.sh`) 가상 입력(`scripts/ctl.ps1`, 맥 `ctl.sh`)으로 조작한다 — 앱 안 자동화 채널
([`src/dev_automation`](src/dev_automation/mod.rs))이 GPUI 에 이벤트를 직접 넣어 **사용자의 진짜 커서·키보드·포커스를 건드리지 않고**,
창이 가려져 있어도 찍힌다. 탭 끌기(떼어 내기 `drag`, 탭 하나짜리 창 합치기 `sdrag`)도 이 길로 시험한다.

```powershell
cargo build
.\scripts\launch.ps1
.\scripts\ctl.ps1 -Batch "drag 616 24 -300 400 16", "windows", "shot C:\....png"
```

- 자동화 채널은 디버그 빌드 + `COMMANDER_AUTOMATION` 일 때만 켜진다 — 릴리스에는 코드가 없다. 접속 파일·앱 출력은 격리 폴더
  (`<target>/automation-data`).
- **OS 가 처리하는 것은 가상 입력이 닿지 않는다** — 타이틀바 끌기로 창 이동, 캡션 단추, 진짜 마우스 캡처. 이것만 아래 OS 경로로 본다.

### OS 경로 — `scripts/drive.ps1` (Windows)

창에 마우스 메시지를 직접 보낸다(PostMessage) — 진짜 커서는 안 움직이지만 GPUI 의 `SetCapture` 등 OS 경로를 탄다.

```powershell
.\scripts\drive.ps1 list                         # 창 핸들·위치
.\scripts\drive.ps1 down <hwnd> 400 24           # 탭 누르기 (창 내용 좌표)
.\scripts\drive.ps1 move <hwnd> 400 24 -300 400  # 창 밖으로 끌기
.\scripts\drive.ps1 up <hwnd> -300 400           # 놓기 → 새 창
```

- 누름을 받은 창이 **진짜 마우스를 캡처**하므로, 시험 중 사용자가 마우스를 움직이면 끌기가 그 자리에서 끝난다(단추 안 눌린 이동 =
  놓친 뗌으로 처리). 같은 이유로 **창 끌기(탭 하나뿐인 창) 시험은 끌리는 창이 진짜 커서 밑을 지나지 않는 경로로** 한다.
- 앱이 여러 개 떠 있으면 `$env:PC_PID` 로 조작할 프로세스를 고른다. 창이 가려져 있으면 `shot` 대신 `pshot <hwnd>`(PrintWindow).
