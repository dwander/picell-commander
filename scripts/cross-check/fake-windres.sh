#!/bin/sh
# 교차 체크용 가짜 리소스 컴파일러 (macOS 쪽) — gpui 빌드 스크립트가 embed-resource 로 Windows 매니페스트를 넣는다.
# embed-resource 는 `-V` 출력이 "GNU windres" 로 시작해야 windres 로 받아들이고, `--output 파일` 로 결과를 받는다.
# `cargo check` 는 링크하지 않으니 빈 파일이면 된다 — scripts/check-windows.sh.
while [ $# -gt 0 ]; do
  case "$1" in
    -V) echo "GNU windres (picell cross-check fake)" ;;
    --output) [ -n "$2" ] && : > "$2"; shift ;;
  esac
  shift
done
exit 0
