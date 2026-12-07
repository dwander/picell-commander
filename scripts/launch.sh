#!/bin/bash
# PicellCommander 자동화 인스턴스 실행 (macOS) — launch.ps1 과 같은 일을 한다. 앱은 활성화되지 않고 뜬다.
#
#   launch.sh [--data-dir <폴더>] [--profile <debug|…>] [--allow-stale] [--keep-state]
#
# 맥은 이 폴더를 SMB 로 열기도 한다 — 빌드는 CARGO_TARGET_DIR(맥 로컬)에 두므로 실행 파일·격리 폴더도 거기서 찾는다.
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$repo/target}"
data_dir="$target/automation-data"
profile="debug"
allow_stale=""
keep_state=""
while [ $# -gt 0 ]; do
  case "$1" in
    --data-dir) data_dir="$2"; shift 2 ;;
    --profile) profile="$2"; shift 2 ;;
    --allow-stale) allow_stale=1; shift ;;   # 일부러 옛 빌드를 볼 때만
    --keep-state) keep_state=1; shift ;;     # 지난 실행의 창 배치(window.json)·칸 너비(layout.json)를 남긴다 — 복원을 볼 때만
    *) echo "알 수 없는 인자: $1" >&2; exit 1 ;;
  esac
done
mkdir -p "$data_dir"
data_dir="$(cd "$data_dir" && pwd)"   # 앱은 절대 경로만 받는다
endpoint="$data_dir/automation.json"

# 같은 격리 폴더로 떠 있는 옛 인스턴스는 먼저 끝낸다.
if [ -f "$endpoint" ]; then
  old_pid="$(plutil -extract pid raw -o - "$endpoint" 2>/dev/null || true)"
  if [ -n "$old_pid" ] && [ "$(ps -p "$old_pid" -o comm= 2>/dev/null | xargs basename 2>/dev/null)" = "PicellCommander" ]; then
    kill "$old_pid"
    for _ in $(seq 50); do kill -0 "$old_pid" 2>/dev/null || break; sleep 0.1; done
  fi
  rm -f "$endpoint"
fi
# 기본은 지난 창 배치를 지운다 — 늘 같은 자리·크기로 연다.
[ -n "$keep_state" ] || rm -f "$data_dir/window.json" "$data_dir/layout.json"

exe="$target/$profile/PicellCommander"
if [ "$profile" = "debug" ]; then build="cargo build"; else build="cargo build --profile $profile"; fi
[ -x "$exe" ] || { echo "$profile 빌드가 없다 — $build 먼저 (CARGO_TARGET_DIR=$target)" >&2; exit 1; }
# 소스가 실행 파일보다 새것이면 옛 빌드로 확인하게 된다.
if [ -z "$allow_stale" ]; then
  newer="$(find "$repo/src" "$repo/assets" "$repo/Cargo.toml" -type f -newer "$exe" -print -quit 2>/dev/null)"
  if [ -n "$newer" ]; then
    echo "$profile 빌드가 소스보다 오래됐다($newer) — $build 먼저 (일부러 옛 빌드면 --allow-stale)" >&2; exit 1
  fi
fi

# 환경변수는 자식에게만. 출력은 파일로 — 이 셸의 파이프를 물고 있으면 스크립트가 안 끝난다.
COMMANDER_TEST_DATA_DIR="$data_dir" COMMANDER_AUTOMATION=1 \
  nohup "$exe" >"$data_dir/stdout.log" 2>"$data_dir/stderr.log" </dev/null &
pid=$!
disown

# 앱이 포트를 열고 접속 파일을 쓸 때까지
for _ in $(seq 150); do
  [ -f "$endpoint" ] && break
  kill -0 "$pid" 2>/dev/null || { echo "앱이 시작 중에 종료됐다 ($data_dir/stderr.log 확인)" >&2; exit 1; }
  sleep 0.2
done
[ -f "$endpoint" ] || { echo "30초 안에 자동화 채널이 열리지 않았다" >&2; exit 1; }
port="$(plutil -extract port raw -o - "$endpoint")"
echo "launched pid=$pid port=$port data=$data_dir (앱 출력: stdout.log / stderr.log)"
