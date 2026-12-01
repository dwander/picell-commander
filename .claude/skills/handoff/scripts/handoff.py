#!/usr/bin/env python3
"""윈도우 ↔ 맥 핸드오프 우편함 — 같은 작업 폴더(맥은 SMB 로 연다)의 .claude/handoff/ 로 확인 요청과 결과를 주고받는다.

  handoff.py whoami                     이 쪽 이름 (win | mac)
  handoff.py new "<제목>"               상대에게 보낼 노트를 템플릿으로 만든다 (state=draft — 상대 감시는 아직 모른다)
  handoff.py set <to-mac|to-win> <state>  노트 상태를 바꾼다: requested(보내기) | working | done | failed
  handoff.py close <to-mac|to-win>      다 읽은 노트를 지운다 (보낸 쪽이 결과를 반영한 뒤)
  handoff.py status                     노트와 상대 감시 상태를 보여 준다
  handoff.py watch [--interval 초]      감시 — 상태가 바뀔 때만 한 줄씩 찍는다 (Monitor 도구로 돌린다)

감시가 찍는 줄 (SKILL.md 가 처리법을 정한다):
  REQUEST <파일> id=… title=…       상대가 나에게 확인을 요청했다 (state=requested)
  REPLY <done|failed> <파일> id=…   내가 보낸 요청에 상대가 결과를 적었다
  WORKING <파일> id=…               상대가 내 요청을 맡아 작업을 시작했다
  PEER <online|offline> <쪽>        상대 감시가 켜졌다 / 끊겼다
  ERROR …                           우편함을 읽지 못했다

표준 라이브러리만 쓴다 — 윈도우(`python`)·맥(`python3`) 어디서나 같은 파일을 돌린다.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
import time
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
BOX = ROOT / ".claude" / "handoff"
# draft: 보내는 쪽이 채우는 중 — 감시가 무시한다(빈 템플릿을 상대가 집어 가지 않게). requested 로 바꾸면 보낸 것이다.
STATES = ("draft", "requested", "working", "done", "failed")
# 상대 감시가 살아 있다고 볼 심장 박동 나이(초). 감시 간격보다 넉넉히 — SMB 지연·시계 차이를 견딘다.
PEER_FRESH_SECS = 30.0
STAMP = re.compile(r"^<!-- handoff (?P<attrs>.*?) -->\s*$")
ATTR = re.compile(r"(\w+)=(\S+)")


def whoami() -> str:
    return "mac" if sys.platform == "darwin" else "win"


def peer_of(side: str) -> str:
    return "mac" if side == "win" else "win"


def note_path(name: str) -> Path:
    if name not in ("to-mac", "to-win"):
        raise SystemExit(f"노트 이름은 to-mac 또는 to-win: {name}")
    return BOX / f"{name}.md"


def now() -> str:
    return datetime.now().strftime("%Y-%m-%dT%H:%M:%S")


def read_note(path: Path) -> tuple[dict[str, str], str] | None:
    """노트의 도장(첫 줄)과 나머지. 없거나 상대가 쓰는 중이라 도장이 덜 써졌으면 None."""
    try:
        text = path.read_text(encoding="utf-8")
    except (FileNotFoundError, PermissionError, OSError):
        return None
    first, _, rest = text.partition("\n")
    match = STAMP.match(first)
    if not match:
        return None
    return dict(ATTR.findall(match.group("attrs"))), rest


def write_note(path: Path, stamp: dict[str, str], body: str) -> None:
    """같은 폴더의 임시 파일에 다 쓴 뒤 바꿔치기 — 상대가 반쯤 쓴 파일을 읽지 않게."""
    attrs = " ".join(f"{k}={v}" for k, v in stamp.items())
    BOX.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=BOX, prefix=".tmp-", suffix=".md")
    with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"<!-- handoff {attrs} -->\n{body}")
    os.replace(tmp, path)


def git_head() -> str:
    # SMB 위에서 맥 git 이 윈도우 인덱스를 고쳐 쓰지 않게 — 읽기만 한다.
    env = dict(os.environ, GIT_OPTIONAL_LOCKS="0")
    try:
        out = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], capture_output=True, text=True, env=env)
        return out.stdout.strip() or "unknown"
    except OSError:
        return "unknown"


TEMPLATE = """# {title}

## 바뀐 것
<무슨 기능을 어디까지 — 받는 쪽이 diff 를 읽기 전에 방향을 잡게 2~5줄>

## 이미 확인한 것
<보내는 쪽에서 돌린 검사·테스트·앱 시나리오 — 받는 쪽이 같은 걸 다시 하지 않게>

## 확인할 것
- [ ] <실행할 수 있게: 명령, 준비물 → 조작 → 기대 결과>

## 조심할 것
<이번 변경이 받는 쪽 OS 에서 다르게 도는 지점, 받는 쪽에서 실패해도 이상하지 않은 것>

## 결과를 받으면
<보낸 쪽이 결과를 읽고 이어서 할 일 — 예: 통과면 사용자에게 보고하고 커밋 여부를 묻는다>

## 결과
(받는 쪽이 채운다 — 항목별 `- [x] … → 통과` / `→ ✖ 원인` / `→ 건너뜀: 이유`, 시각, 고친 파일)
"""


def cmd_new(title: str) -> None:
    me = whoami()
    path = note_path(f"to-{peer_of(me)}")
    existing = read_note(path)
    if existing and existing[0].get("state") in ("draft", "requested", "working"):
        raise SystemExit(f"상대가 아직 끝내지 않은 노트가 있다({existing[0].get('state')}): {path} — 끝나길 기다리거나 사용자에게 묻는다")
    stamp = {
        "id": datetime.now().strftime("%Y%m%d-%H%M%S"),
        "from": me,
        "to": peer_of(me),
        "state": "draft",
        "head": git_head(),
        "updated": now(),
    }
    write_note(path, stamp, TEMPLATE.format(title=title))
    print(path)


def cmd_set(name: str, state: str) -> None:
    if state not in STATES:
        raise SystemExit(f"상태는 {', '.join(STATES)} 중 하나: {state}")
    path = note_path(name)
    note = read_note(path)
    if note is None:
        raise SystemExit(f"노트가 없거나 도장을 읽지 못했다: {path}")
    stamp, body = note
    stamp["state"] = state
    stamp["updated"] = now()
    write_note(path, stamp, body)
    print(f"{name}: state={state}")


def cmd_close(name: str) -> None:
    path = note_path(name)
    path.unlink(missing_ok=True)
    print(f"{name}: 지움")


def heartbeat_age(side: str) -> float | None:
    try:
        return time.time() - (BOX / f"{side}.alive").stat().st_mtime
    except OSError:
        return None


def cmd_status() -> None:
    me = whoami()
    print(f"나: {me}   우편함: {BOX}")
    for name in ("to-mac", "to-win"):
        note = read_note(note_path(name))
        if note is None:
            print(f"  {name}: 없음")
            continue
        stamp, body = note
        title = next((line[2:] for line in body.splitlines() if line.startswith("# ")), "")
        print(f"  {name}: state={stamp.get('state')} id={stamp.get('id')} updated={stamp.get('updated')} — {title}")
    for side in ("win", "mac"):
        age = heartbeat_age(side)
        live = age is not None and age < PEER_FRESH_SECS
        print(f"  {side} 감시: {'켜짐' if live else '꺼짐'}" + (f" (마지막 박동 {age:.0f}초 전)" if age is not None else ""))


def cmd_watch(interval: float) -> None:
    me, peer = whoami(), peer_of(whoami())
    incoming, outgoing = note_path(f"to-{me}"), note_path(f"to-{peer}")
    seen: set[tuple[str, str, str]] = set()  # (파일, id, state) — 같은 사건을 두 번 찍지 않는다
    peer_live: bool | None = None
    alive = BOX / f"{me}.alive"
    failures = 0

    def emit(line: str) -> None:
        print(line, flush=True)

    while True:
        try:
            BOX.mkdir(parents=True, exist_ok=True)
            alive.write_text(now(), encoding="utf-8")
            note = read_note(incoming)
            if note:
                stamp, body = note
                key = (incoming.name, stamp.get("id", ""), stamp.get("state", ""))
                if stamp.get("state") == "requested" and key not in seen:
                    seen.add(key)
                    title = next((line[2:] for line in body.splitlines() if line.startswith("# ")), "")
                    emit(f"REQUEST {incoming.relative_to(ROOT).as_posix()} id={stamp.get('id')} title={title}")
            note = read_note(outgoing)
            if note:
                stamp, _ = note
                state = stamp.get("state", "")
                key = (outgoing.name, stamp.get("id", ""), state)
                if state in ("working", "done", "failed") and key not in seen:
                    seen.add(key)
                    rel = outgoing.relative_to(ROOT).as_posix()
                    emit(f"WORKING {rel} id={stamp.get('id')}" if state == "working" else f"REPLY {state} {rel} id={stamp.get('id')}")
            age = heartbeat_age(peer)
            live = age is not None and age < PEER_FRESH_SECS
            if live != peer_live:
                if peer_live is not None or live:
                    emit(f"PEER {'online' if live else 'offline'} {peer}")
                peer_live = live
            failures = 0
        except OSError as error:
            failures += 1
            if failures == 3:  # 마운트가 끊긴 등 — 한 번만 알리고 계속 시도한다
                emit(f"ERROR 우편함을 읽지 못한다: {error}")
        time.sleep(interval)


def main(argv: list[str]) -> None:
    # 윈도우 콘솔 기본 인코딩(cp949 등)으로는 한글·기호가 깨지거나 예외가 난다 — 감시 줄을 읽는 쪽은 UTF-8 로 받는다.
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    if not argv:
        print(__doc__)
        return
    cmd, rest = argv[0], argv[1:]
    if cmd == "whoami":
        print(whoami())
    elif cmd == "new" and rest:
        cmd_new(" ".join(rest))
    elif cmd == "set" and len(rest) == 2:
        cmd_set(rest[0], rest[1])
    elif cmd == "close" and len(rest) == 1:
        cmd_close(rest[0])
    elif cmd == "status":
        cmd_status()
    elif cmd == "watch":
        interval = float(rest[1]) if len(rest) == 2 and rest[0] == "--interval" else 3.0
        cmd_watch(interval)
    else:
        print(__doc__)
        raise SystemExit(2)


if __name__ == "__main__":
    main(sys.argv[1:])
