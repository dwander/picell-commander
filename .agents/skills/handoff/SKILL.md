---
name: handoff
description: 윈도우 PC 와 맥북의 Codex 세션이 같은 작업 폴더(맥은 SMB 로 연다)의 우편함(.claude/handoff/ — Claude 세션과 같은 우편함)으로 서로 확인을 요청하고 결과를 돌려준다. 감시를 켜 두면 상대가 남긴 요청을 감지해 자동으로 작업을 시작하고, 내가 보낸 요청에 결과가 오면 읽고 이어 간다. "맥에서 확인해 줘", "윈도우에 요청", "핸드오프 감시 켜", "맥 결과 기다려", "상대 작업 확인" 요청이나 /handoff 에 사용.
---

# 윈도우 ↔ 맥 핸드오프

윈도우(`D:\projects\picell-commander`)와 맥(`/Volumes/projects/picell-commander` — 윈도우 `D:\projects` 를 SMB 공유
`projects` 로 마운트)은 **같은 작업 트리**를 본다 —
파일을 옮길 필요가 없다. 대신 누가 언제 무엇을 하는지 우편함으로 맞춘다. 맥 세션도 이 폴더에서 열리므로 이 스킬·스크립트를 함께 쓴다.

```
s=.agents/skills/handoff/scripts/handoff.py      # 윈도우: python $s …   맥: python3 $s …
```

| 파일 (`.claude/handoff/`, gitignore — Claude 세션과 함께 쓴다) | 뜻 |
|---|---|
| `to-mac.md` / `to-win.md` | 그쪽에 보내는 확인 요청 노트 — 첫 줄 도장에 상태 |
| `win.alive` / `mac.alive` | 감시가 켜져 있다는 심장 박동(3초마다) |

## 상태와 주인 — 한 노트를 동시에 쓰지 않는다

```
draft ──(보냄)──▶ requested ──(받는 쪽이 맡음)──▶ working ──▶ done | failed ──(보낸 쪽이 읽고)──▶ close(지움)
 보낸 쪽이 채움                                  받는 쪽만 씀                     보낸 쪽만 씀
```

- 상태는 **스크립트로만** 바꾼다(`set`) — 도장을 손으로 고치지 않는다. 본문(결과 칸 등)은 주인일 때 Edit 으로.
- **내 요청이 `requested`·`working` 인 동안 나는 추적 파일을 고치지 않는다** — 상대가 그 트리를 빌드·수정하는 중이다.
  읽기·계획·문서 작업만 하거나 기다린다. 급하면 사용자에게 묻는다.
- 한 방향에 노트는 하나 — 끝나지 않은 노트가 있으면 `new` 가 거절한다.

## 감시 켜기 (자동으로 시작하려면 필수)

`Monitor` 도구로 감시를 돌린다 — 사건이 생길 때만 한 줄씩 알림이 온다:

- command: `python .agents/skills/handoff/scripts/handoff.py watch` (맥은 `python3`)
- description: `handoff 우편함 (상대 요청·결과)`, timeout_ms: 최대값

**감시가 만료되면 다시 건다**(Monitor 는 최대 30분). 켜자마자 이미 와 있던 요청·결과도 한 번 찍힌다.
세션을 시작했는데 사용자가 다른 말을 안 했으면 먼저 `status` 로 밀린 일을 보고, 필요하면 감시를 켠다.

## 사건별 처리

### `REQUEST <파일> id=… title=…` — 상대가 나에게 확인을 요청했다
1. `set to-<나> working` 으로 **먼저 맡는다** — 상대가 "시작됨" 을 안다.
2. 노트를 읽는다(바뀐 것 → 이미 확인한 것 → 확인할 것 → 조심할 것). diff 는 아래 "작업 트리 읽기" 로.
3. `## 확인할 것` 을 아래 [쪽별 실행](#쪽별-실행)대로 돌린다. 사용자 손이 필요한 항목(화면 보고 판단·끌어 놓기 등)은
   사용자에게 요청하고 기다린다 — 사용자가 없으면 `→ 건너뜀: 사용자 확인 필요` 로 남긴다.
4. 결과를 노트 `## 결과` 에 Edit 으로 적는다 — 항목별 `- [x] … → 통과` / `- [ ] … → ✖ <원인>` / `→ 건너뜀: <이유>`,
   시각, **내가 고친 파일과 이유**(고쳤으면). 다른 칸은 건드리지 않는다.
5. 모두 통과면 `set … done`, 하나라도 실패면 `set … failed`. 사용자에게도 같은 내용을 짧게 보고한다.

### `WORKING <파일>` — 상대가 내 요청을 맡았다
사용자에게 한 줄로 알리고 기다린다(추적 파일 고치지 않기).

### `REPLY done|failed <파일>` — 내 요청에 결과가 왔다
1. 노트의 `## 결과` 와 항목 체크를 읽는다. 상대가 고친 파일이 있으면 `git diff` 로 확인한다.
2. `## 결과를 받으면` 에 적어 둔 대로 이어 간다 — **커밋·푸시처럼 사용자 승인이 필요한 일은 여기 적혀 있어도 사용자에게
   먼저 묻는다**(AGENTS.md: UI 변경은 사용자 확인 뒤 커밋). failed 면 원인부터 고친다.
3. 다 반영했으면 `close to-<상대>` 로 노트를 지운다.

### `PEER online|offline <쪽>` · `ERROR …`
알리기만 한다. 요청을 보내려는데 상대 감시가 꺼져 있으면 사용자에게 "상대 세션에서 /handoff 감시를 켜 달라" 고 한다.

## 요청 보내기

1. `handoff.py new "<작업 한 줄>"` → `draft` 노트가 생긴다(상대 감시는 아직 모른다). 칸을 채운다(실행할 수 있게 — 명령,
   준비물 → 조작 → 기대 결과. "잘 되는지 확인" 금지). 맥 확인은 **OS 차이가 날 수 있는 변경에만** 요청한다(AGENTS.md 커밋 전 체크).
2. `status` 로 상대 감시가 켜져 있는지 본다 — 꺼져 있으면 사용자에게 알린다.
3. 내 감시가 꺼져 있으면 **먼저** 켠다 — 결과가 오면 알림이 온다.
4. `set to-<상대> requested` 로 보낸다. 기다리는 동안 추적 파일은 고치지 않는다.

## 쪽별 실행

### 맥 (SMB 위)
- **빌드 산출물은 맥 로컬에** — `export CARGO_TARGET_DIR="$HOME/Library/Caches/picell-commander/target"`.
  작업 폴더의 `target/` 은 윈도우 것이다(덮어쓰면 윈도우 빌드가 깨지고, SMB 빌드는 느리다). 모든 cargo 명령 앞에.
- 기본 검사: `cargo clippy --all-targets`(경고 0), `cargo test`. 바뀐 게 `cfg(target_os = "macos")` 쪽이면 특히.
  `../gpui-fast`·`../gpui-component` 도 SMB 의 윈도우 사본(`/Volumes/projects/gpui-fast` 등)을 그대로 쓴다 — 포크 변경까지
  같이 검증된다.
- **마운트가 안 보이면**(`/Volumes/projects` 없음 — 감시가 `ERROR` 를 찍는다) 사용자에게 Finder ⌘K 로 윈도우의 `projects`
  공유를 다시 마운트해 달라고 한다. 스스로 마운트하려 들지 않는다.
- 앱 확인: **`/run-app` 격리 실행** — `scripts/launch.sh` 로 자동화 인스턴스를 띄우고 `scripts/ctl.sh` 로 클릭·끌기(탭 떼어 내기 `drag`,
  창 합치기 `sdrag`)·스크린샷을 한다. 사용자 커서·포커스를 건드리지 않으니 탭 끌기도 맥 세션이 직접 시험한다. 타이틀바 끌기로 창 이동·
  신호등처럼 OS 가 처리하는 것만 사용자에게 요청한다. `shot` 은 화면 기록 권한이 필요하다(없으면 사용자에게 허용을 요청).
- **git 은 읽기만** — `GIT_OPTIONAL_LOCKS=0 git -c diff.autoRefreshIndex=false diff …`. 맥 git 이 SMB 너머 윈도우 인덱스를
  쓰면 `index.lock` 이 남아 윈도우 git 을 막는다(picell-gpui 실측). **커밋은 윈도우가 한다.**
- 코드를 고쳐야 하면 `working` 인 동안에만, 노트 결과에 파일과 이유를 적는다(윈도우가 diff 로 보고 커밋한다).

### 윈도우
- 기본 검사는 커밋 관문과 같다(`scripts/precommit.ps1`). 앱 확인은 `/run-app` 격리 실행, OS 경로만 `scripts/drive.ps1`(AGENTS.md "앱 실행·검증").
- 맥이 고친 파일은 `git diff` 로 보고, 커밋은 사용자 확인 뒤에.

## 작업 트리 읽기

노트가 말하는 변경은 `git diff HEAD --stat`·`git diff HEAD` 로 본다(맥은 위 읽기 전용 형태로). 새 파일은 `git status --short`
(맥은 `GIT_OPTIONAL_LOCKS=0`). 노트 도장의 `head` 와 지금 HEAD 가 다르면 보낸 뒤 커밋이 더 생긴 것 — 결과에 적는다.
