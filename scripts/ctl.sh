#!/bin/bash
# 자동화 인스턴스에 명령을 보낸다 (macOS) — ctl.ps1 과 같은 일을 한다.
#
#   ctl.sh click 812 440                    ctl.sh key cmd-w
#   ctl.sh drag 400 24 -300 500 20          ctl.sh shot ~/tmp/01.png
#   ctl.sh -b "click 10 20" -b "key escape" -b "shot 02.png"    (한 연결로 여러 명령)
#   --data-dir <폴더> 로 다른 인스턴스를 고른다.
#
# 명령 문법은 src/dev_automation/protocol.rs 모듈 문서. 좌표는 shot PNG 의 픽셀 좌표 그대로.
# 응답은 한 줄씩 `ok [JSON]` / `err <사유>`. err 가 나오면 거기서 멈추고 exit 1.
set -uo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
target="${CARGO_TARGET_DIR:-$repo/target}"
data_dir="$target/automation-data"
lines=()
rest=()
while [ $# -gt 0 ]; do
  case "$1" in
    -b|--batch) lines+=("$2"); shift 2 ;;
    --data-dir) data_dir="$2"; shift 2 ;;
    *) rest+=("$1"); shift ;;
  esac
done
[ ${#rest[@]} -gt 0 ] && lines+=("${rest[*]}")
[ ${#lines[@]} -gt 0 ] || { echo "보낼 명령이 없다" >&2; exit 1; }

endpoint="$data_dir/automation.json"
[ -f "$endpoint" ] || { echo "자동화 인스턴스가 없다 — launch.sh 먼저" >&2; exit 1; }
pid="$(plutil -extract pid raw -o - "$endpoint")"
port="$(plutil -extract port raw -o - "$endpoint")"
token="$(plutil -extract token raw -o - "$endpoint")"
kill -0 "$pid" 2>/dev/null || { echo "자동화 인스턴스(pid $pid)가 종료됐다 — launch.sh 로 다시 띄울 것" >&2; exit 1; }

# shot 경로는 앱 프로세스의 작업 폴더가 아니라 **여기** 기준으로 풀어 절대 경로로 보낸다.
for i in "${!lines[@]}"; do
  if [[ "${lines[$i]}" =~ ^[[:space:]]*shot[[:space:]]+(--no-cursor[[:space:]]+)?(.+)$ ]]; then
    flag="${BASH_REMATCH[1]}"; path="${BASH_REMATCH[2]}"
    path="${path/#\~/$HOME}"
    [[ "$path" = /* ]] || path="$PWD/$path"
    mkdir -p "$(dirname "$path")"
    lines[$i]="shot $flag$path"
  fi
done

exec 3<>"/dev/tcp/127.0.0.1/$port" || { echo "접속 실패 (port $port)" >&2; exit 1; }
# hold 등 긴 명령도 기다린다
READ_TIMEOUT=60
printf 'auth %s\n' "$token" >&3
IFS= read -r -t "$READ_TIMEOUT" hello <&3
[ "$hello" = "ok" ] || { echo "인증 실패: $hello" >&2; exit 1; }

code=0
for line in "${lines[@]}"; do
  printf '%s\n' "$line" >&3
  if ! IFS= read -r -t "$READ_TIMEOUT" reply <&3; then
    echo "$line -> (응답 없음)"; code=1; break
  fi
  echo "$line -> $reply"
  [[ "$reply" == ok* ]] || { code=1; break; }
done
exec 3>&-
exit $code
