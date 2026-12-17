---
name: run-app
description: PicellCommander(네이티브 GPUI 데스크톱 앱, Windows·macOS)를 격리된 자동화 인스턴스로 띄우고 가상 입력(클릭·끌기·키·스크린샷)으로 실제 동작을 확인한다. 사용자의 진짜 커서·키보드·포커스를 건드리지 않는다. 앱 실행·UI 확인·탭 끌기 시험·스크린샷 요청이나 변경이 실제 앱에서 동작하는지 검증할 때 사용.
---

# PicellCommander 격리 실행·조작

네이티브 GPUI 앱이라 웹·Electron 식 검증(Playwright 등)이 맞지 않는다. **기본은 자동화 인스턴스 + 가상 입력**이다 —
앱 안의 개발용 자동화 채널([`src/dev_automation/`](../../../src/dev_automation/mod.rs))이 GPUI 에 이벤트를 직접 넣으므로
사용자가 다른 창에서 일하는 중에도 시험할 수 있고, 앱 창이 다른 창 뒤에 가려져 있어도 된다. 조작 지점은 창 위에
가상 커서(파란 테두리 화살촉)로 그려진다. (picell-gpui 의 `/run-app` 을 가져왔다.)

## 1. 빌드

```powershell
cargo build          # 기본(디버그). 자동화 채널은 debug_assertions 에만 들어간다 — 순수 --release 에는 없다
```

- ⚠ 빌드가 "failed to remove file …PicellCommander.exe" 로 실패하면 누군가 그 exe 를 실행 중이다. 내가 띄운 게 아니면
  (`Get-CimInstance Win32_Process -Filter "Name='PicellCommander.exe'"` 로 부모 프로세스·시작 시각 확인) **끄지 말고 사용자에게 묻는다.**
- 맥은 `export CARGO_TARGET_DIR="/Volumes/SN740_1TB/dev/caches/picell-commander/target"` 뒤에 빌드한다(작업 폴더가 SMB 일 때 — `/handoff`). 외장 SSD(SN740_1TB) 자리로, 셸 `cargo()` 함수가 쓰는 곳과 같다 — SSD 가 없으면 빌드하지 않는다.
  아래 스크립트들이 같은 변수로 실행 파일·격리 폴더를 찾는다.

## 2. 실행 — `scripts/launch.ps1` (맥 `scripts/launch.sh`)

```powershell
.\scripts\launch.ps1                  # → launched pid=… port=… data=<target>\automation-data
```

- 창은 **포커스 없이** 뜨고 콘솔 창도 만들지 않는다. 앱 출력은 격리 폴더의 `stdout.log`·`stderr.log`.
- **소스가 exe 보다 새것이면 띄우지 않는다** — 빌드 먼저(옛 빌드로 확인하는 사고 방지). 일부러면 `-AllowStale`.
- 같은 격리 폴더의 옛 인스턴스는 알아서 끄고 다시 띄운다(다른 PicellCommander 는 건드리지 않는다).
- 첫 창은 늘 **1180×760, 주 모니터 가운데**에 기본 칸 너비다 — 앱은 마지막 창 배치를 격리 폴더의 `window.json`, 칸 너비(사이드바·
  두 판 나눔·패널)를 `layout.json` 에 남기는데(사용자 것은 건드리지 않는다) 스크립트가 띄울 때마다 둘 다 지운다. 복원을 시험할 때만
  `-KeepState`(맥 `--keep-state`)로 남긴다. 창 배치 저장은 창이 멎고 0.5초 뒤라 `Stop-Process` 전에 잠깐 기다린다(칸 너비는 끌기를
  마칠 때 바로 쓴다).
- 끝: `Stop-Process -Id <pid>` (맥 `kill <pid>`) — **빌드 전에 꼭 끈다**(exe 잠김).

## 3. 조작 — `scripts/ctl.ps1` (맥 `scripts/ctl.sh -b "…" -b "…"`)

```powershell
.\scripts\ctl.ps1 click 772 24                                   # [+] 새 탭
.\scripts\ctl.ps1 -Batch "drag 616 24 -300 400 16", "windows"    # 탭을 창 밖으로 떼어 내기 → 새 창
.\scripts\ctl.ps1 -Batch "target <id>", "sdrag 388 1072 990 694 16"   # 탭 하나짜리 창을 다른 창 탭줄에 합치기
.\scripts\ctl.ps1 -Batch "target main", "shot C:\…\01.png"
```

| 명령 | 하는 일 |
|---|---|
| `shot [--no-cursor] <경로>` | 대상 창 클라이언트 영역 PNG. **가려진 창도** 찍힌다(Windows `PrintWindow`, 맥 `screencapture -l`) |
| `click X Y [right\|middle] [double] [ctrl-shift…]` | 클릭 — 가운데 단추 클릭이 탭 닫기 |
| `move X Y` · `down X Y` · `up X Y` | 호버 확인 / **누른 채 스크린샷**(down → move → shot → up) |
| `drag X1 Y1 X2 Y2 [단계수]` | 창 좌표 끌기 — **창 밖 좌표(음수·창 크기 넘는 값)도 된다**. 누른 창이 끝까지 받는다(OS 마우스 캡처처럼) |
| `sdrag X1 Y1 X2 Y2 [단계수]` | **화면 공간**(`windows` 의 x·y) 끌기 — 걸음마다 창의 지금 자리로 바꿔 넣는다. 끌리는 창이 커서를 따라 움직이는 탭 하나짜리 창 끌기에 쓴다 |
| `key <조합>...` · `hold <조합> <ms>` · `type <텍스트>` | GPUI 키 문법(`escape`, `ctrl-w`, `secondary-…`) |
| `scroll X Y up\|down\|left\|right [칸수]` | 휠 |
| `wait [프레임수]` | 프레임이 그려질 때까지 |
| `cursor on\|off` | 가상 커서 표시 |
| `windows` · `target <main\|제목 일부\|id>` | 창 목록(JSON — id·크기·**화면 원점 x·y**·active) / 명령 받을 창 바꾸기 |

- **좌표 = `shot` PNG 의 픽셀 좌표**(창 클라이언트 기준 물리 px). 배율 환산은 앱이 한다. 탭줄 치수는 [`src/ui/chrome.rs`](../../../src/ui/chrome.rs)·
  [`src/tabs/layout.rs`](../../../src/tabs/layout.rs) 상수로 계산할 수 있다(기본 창 1180 폭: 탭 몸통 x = 52 + 칸×232, y 7~40, [+] 가운데 ≈ (772, 24)).
- 모든 입력 명령은 **결과가 그려진 뒤** `ok` 를 돌려준다 — 바로 `shot` 해도 된다.
- 응답: `ok [JSON]` / `err <사유>`. err 에서 멈추고 exit 1.
- **찍은 PNG 는 반드시 Read 로 열어 눈으로 본다.**
- 다른 창 좌표로 옮기기: `windows` 의 원점 차이를 더한다 — 창 A 좌표 (x, y) 는 화면 (A.x + x, A.y + y). `sdrag` 은 화면 좌표를 그대로 받는다.

## 4. 가상 입력으로 안 되는 것 — OS 경로

자동화 채널은 **GPUI 안의 동작만** 흉내 낸다. OS 가 처리하는 것은 닿지 않는다:

- 타이틀바 빈 곳 끌기로 창 이동·두 번 눌러 최대화, 창 가장자리 크기 조절, 최소화·최대화·닫기 캡션 단추(스냅 레이아웃)
- 진짜 마우스 캡처(`SetCapture`) — 탭 끌기 판정 자체는 가상 입력으로 같은 길을 타지만, "창 밖에서 진짜 마우스를 뗐을 때" 같은
  OS 동작은 여기서 안 보인다

이런 건 [`scripts/drive.ps1`](../../../scripts/drive.ps1)(Windows — 창에 마우스 메시지를 보낸다, 진짜 커서는 안 움직인다)이나
사용자 손으로 확인한다. drive.ps1 의 함정은 CLAUDE.md "앱 실행·검증" 에 있다.

## 함정

- **사용자의 진짜 마우스가 창 위에 있으면 실제 이동 이벤트가 가상 입력 사이에 끼어든다** — 포커스가 없어도 OS 는 커서 아래
  창에 이동을 보내고, 끌리는 창이 진짜 커서 밑으로 옮겨질 때도 보낸다. 자동화 인스턴스에서는 탭 끌기가 단추 안 눌린 이동으로
  끝나지 않게 해 두었지만(`tabs::drag::handle_mouse_move`), 호버 같은 다른 상태는 흔들릴 수 있다. 결과가 보낸 좌표로 설명되지
  않으면 같은 순서를 다시 돌려 재현부터 본다.
- 가상 커서가 움직이면 그 창이 한 번 다시 그려진다 — "상태는 바뀌었는데 화면이 안 바뀐다"(notify 누락) 류를 볼 땐 `cursor off`.
- 클로킹된 창(탭 하나짜리 창이 다른 탭줄 위에서 감춰진 동안)은 프레임이 안 와서 명령마다 최대 1초씩 기다린다 — 정상이다.
- 토글은 **홀수 번**으로 확인한다.
- **최소화된 창은 찍을 수 없다**(`shot` 이 err). 가려진 건 괜찮다.
- **최대화는 시험하지 않는다** — GPUI 가 최대화로 열기·풀기(`zoom_window`, Esc 길게 누르기의 최대화 칸)를 `ShowWindowAsync` 로 해서
  창이 활성화된다(사용자 포커스를 가져간다). `window.json` 에 `"maximized": true` 를 넣고 `-KeepState` 로 띄우는 것도 같다.
  전체화면(F11·캡션 단추·타이틀바 두 번 누르기·Esc 길게)은 포커스를 건드리지 않는다.

## macOS

같은 채널을 bash 스크립트로 쓴다 — 명령 문법·좌표 규칙은 위와 같다.

```bash
export CARGO_TARGET_DIR="/Volumes/SN740_1TB/dev/caches/picell-commander/target"   # SMB 작업 폴더일 때
cargo build
scripts/launch.sh                                   # 앱을 활성화하지 않고 띄운다
scripts/ctl.sh -b "drag 616 24 -300 400 16" -b "windows" -b "shot $TMPDIR/01.png"
kill <launch 가 출력한 pid>
```

- `shot` 은 **화면 기록 권한**이 필요하다(앱을 띄운 터미널/편집기에 붙는다). 없으면 `err` 로 알려 준다.
- ⚠ **창이 완전히 가려지면 그리기가 멈춘다**(occlusion) — 입력은 들어가고 `ok` 도 오지만 `shot` 이 옛 화면을 찍는다. 창 일부를
  드러낸다: `osascript -e 'tell application "System Events" to tell (first process whose unix id is <pid>) to set position of window 1 to {0, 107}'`
- 포커스 가드는 **앱 단위**다 — 명령 실행 중에 우리 앱이 활성화되면 직전 앱을 다시 활성화한다. 시작할 때의 앱 활성화도
  자동화 모드에선 건너뛴다 — ⌘Q 는 안 먹고, 종료는 `kill` 로 한다.
- ⚠ **전체화면(⌃⌘F) 시험** — 앱이 활성화되지 않으니 전체화면 Space 가 화면에 안 나와 프레임이 안 온다. 명령마다 프레임을 1초씩
  기다리다 넘기므로 `key escape` 도 키다운과 키업 사이가 길어져 **Esc 길게 누르기로 판정돼 전체화면을 나가 버리고**, `shot` 은
  "could not create image" 로 실패한다. 명령 사이(가드 1.5초 밖)에
  `osascript -e 'tell application "System Events" to set frontmost of (first process whose unix id is <pid>) to true'` 로 앱을
  앞으로 가져오면 정상이다 — 사용자 화면이 그 Space 로 넘어가므로 먼저 알린다. 전체화면 창 `shot` 위의 32pt 검은 띠는 창 단위
  캡처가 붙이는 것이다(실제 화면엔 없다).
- `drive.ps1` 은 Windows 전용이다. 맥에서 OS 경로(진짜 마우스 캡처·창 이동·디스플레이 넘나들기)는 `cliclick`(진짜 커서를
  움직인다 — 사용자에게 먼저 알린다)으로 본다. 함정(맥 세션 실측):
  - `-` 로 시작하는 좌표는 **상대값**이다 — 왼쪽 보조 모니터 같은 음수 절대 좌표는 `dm:=-40,=300` 처럼 `=` 를 붙인다.
  - `kp:esc` 는 앱에 키 이벤트로 오지 않는다 — Esc 는 `osascript -e 'tell application "System Events" to key code 53'`.
  - `du:` 가 가끔 나가지 않아 OS 가 단추를 눌린 채로 본다(앱이 뗌을 놓친 것처럼 보인다) — `NSEvent.pressedMouseButtons` 로 확인하고 다시 뗀다.
  - 명령 하나에 `dm:` 을 몰아 보내면 걸음마다 ~220ms 걸린다 — 손 속도로 끌려면 걸음마다 따로 부른다.
  - 화면 아래 끝(Dock)을 누르지 않게 창 안쪽 좌표를 계산해 쓴다.
  - 창 프레임 기록은 `CGWindowListCreateDescriptionFromArray`(창 ID 를 `CFArrayCreate` 원시 값 배열로)로 5ms 간격까지 된다 —
    `CGWindowListCopyWindowInfo` 전체 조회는 한 번에 ~10ms.
