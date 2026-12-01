#!/bin/bash
# macOS 에서 Windows 대상 cargo check — 앱의 Windows cfg 코드(façade 의 Windows 갈래)를 Windows 없이 타입 검사한다
# (check-mac.ps1 짝, picell-gpui 의 같은 이름 스크립트에서 가져왔다).
#
#   scripts/check-windows.sh            # 앱 크레이트
#   scripts/check-windows.sh --tests    # 테스트까지
#
# 처음 한 번: rustup target add x86_64-pc-windows-gnu
# GNU 대상을 쓰는 까닭 — 가짜 컴파일러가 `-o` 인자 형식 하나만 다루면 된다. 앱 코드는 target_env 로 가르지 않는다.
# 링크·실행·HLSL 셰이더는 보지 않는다. 결과는 target/x86_64-pc-windows-gnu 에 따로 쌓인다.
set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
shims="$root/scripts/cross-check"
target="x86_64-pc-windows-gnu"
env_name="$(echo "$target" | tr '-' '_')"

export "CC_$env_name=$shims/fake-cc.sh"
export "CXX_$env_name=$shims/fake-cc.sh"
export "AR_$env_name=$shims/fake-ar.sh"
# gpui 빌드 스크립트가 embed-resource 로 Windows 매니페스트를 넣는다 — 없으면 x86_64-w64-mingw32-windres 를 찾다 멈춘다.
export "RC_$env_name=$shims/fake-windres.sh"
# gpui_windows 는 debug-assertions 를 꺼 둬서(Cargo.toml — 창 생성 지연) 빌드 스크립트가 미리 컴파일한 셰이더를 만든다 —
# 맥에는 fxc 가 없으니 빈 헤더만 쓰는 가짜를 준다(check 는 셰이더 바이트를 쓰지 않는다). 맥 세션 실측.
export GPUI_FXC_PATH="$shims/fake-fxc.sh"

cd "$root" || exit 1
# 맥은 CARGO_TARGET_DIR(로컬)에 빌드한다 — 빈 파일 채우기가 그 경로를 봐야 한다.
build_root="${CARGO_TARGET_DIR:-$root/target}/$target"
for attempt in 1 2 3; do
  log="$(mktemp)"
  cargo check --target "$target" "$@" 2>&1 | tee "$log"
  status="${PIPESTATUS[0]}"
  if [ "$status" -eq 0 ]; then
    # 경고 0 이 규칙이다 — 경로 의존 포크의 경고는 빼고 앱 크레이트만 센다.
    if grep -q '^warning: `picell-commander` .* generated [0-9]* warning' "$log"; then
      echo "[check-windows] 앱 경고가 있다 — Windows 에서도 경고 0 이어야 한다"
      rm -f "$log"; exit 1
    fi
    rm -f "$log"; exit 0
  fi
  # 반대 OS 호스트에서만 만드는 빌드 산출물(include_bytes!)이 없어 멈췄으면 빈 파일을 두고 다시 돈다.
  missing="$(grep -o "couldn't read \`[^\`]*\`" "$log" | sed "s/couldn't read \`//; s/\`$//" | grep "^$build_root/.*/out/" | sort -u)"
  rm -f "$log"
  [ -n "$missing" ] || exit 1
  echo "$missing" | while read -r file; do
    echo "[check-windows] 반대 OS 호스트 전용 산출물 자리에 빈 파일: $file"
    mkdir -p "$(dirname "$file")" && : > "$file"
  done
done
exit 1
