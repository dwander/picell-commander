#!/bin/bash
# 커밋 관문 (macOS) — precommit.ps1 짝. git pre-commit 훅이 부른다.
#
#   0. git diff --cached --check     — 공백·줄바꿈 사고 (모든 커밋)
#   1. cargo clippy --all-targets    — 앱 경고 0
#   2. cargo test                    — 소스 규칙(src/source_rules.rs)과 순수 로직 단위 테스트
#   3. 문서 링크(rustdoc)             — 앱 경고 0
#   4. Windows 대상 교차 체크(scripts/check-windows.sh, 테스트 구성까지)
set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 1

fail() { echo "[관문] 실패: $1 — 고친 뒤 다시 커밋한다 (CLAUDE.md 커밋 전 체크)"; exit 1; }

echo "[관문] 공백·줄바꿈"
git diff --cached --check || fail "공백·줄바꿈"

code="$(git diff --cached --name-only | grep -E '\.rs$|(^|/)Cargo\.(toml|lock)$|^\.cargo/')"
if [ -z "$code" ]; then
  echo "[관문] 코드 변경이 없는 커밋 — 빌드 검사는 건너뜀"
  exit 0
fi

# 앱 크레이트 경고만 센다 — 경로 의존 포크의 경고는 우리 몫이 아니다.
run_no_app_warnings() {
  local log; log="$(mktemp)"
  cargo "$@" >"$log" 2>&1
  local status=$?
  grep -E '^(warning|error)|^\s+--> ' "$log"
  if [ $status -ne 0 ]; then rm -f "$log"; return 1; fi
  if grep -q '^warning: `picell-commander` .* generated [0-9]* warning' "$log"; then
    echo "[관문] 앱 경고가 있다 — 경고 0 이 규칙이다"; rm -f "$log"; return 1
  fi
  rm -f "$log"
}

echo "[관문] cargo clippy --all-targets"; run_no_app_warnings clippy --all-targets || fail "cargo clippy --all-targets"
echo "[관문] cargo test (소스 규칙·단위 테스트)"
cargo test -q 2>&1 | grep -E '^\[|panicked|test result|^error|FAILED'
[ "${PIPESTATUS[0]}" -eq 0 ] || fail "cargo test"
echo "[관문] 문서 링크 (rustdoc)"; run_no_app_warnings doc --no-deps --document-private-items || fail "문서 링크"
echo "[관문] Windows 대상 교차 체크"
"$root/scripts/check-windows.sh" >/dev/null 2>&1 || "$root/scripts/check-windows.sh" || fail "Windows 대상 교차 체크"
"$root/scripts/check-windows.sh" --tests >/dev/null 2>&1 || "$root/scripts/check-windows.sh" --tests || fail "Windows 대상 교차 체크 --tests"
echo "[관문] 통과"
