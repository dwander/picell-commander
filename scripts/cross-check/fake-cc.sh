#!/bin/sh
# 교차 체크용 가짜 C/C++ 컴파일러 (macOS 쪽, fake-cc.cmd 짝) — `-o 파일` 로 받은 출력만 빈 파일로 만든다.
# `cargo check` 는 링크하지 않으니 C 의존의 오브젝트가 진짜일 필요가 없다 — scripts/check-windows.sh.
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ] && [ -n "$2" ]; then
    : > "$2"
    shift
  fi
  shift
done
exit 0
