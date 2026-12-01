#!/bin/sh
# 교차 체크용 가짜 fxc — `/Fh 파일 /Vn 이름` 으로 받은 헤더만 빈 바이트 배열로 만든다(셰이더는 컴파일하지 않는다).
out=""; name="g_shader"
while [ $# -gt 0 ]; do
  case "$1" in
    /Fh) out="$2"; shift ;;
    /Vn) name="$2"; shift ;;
  esac
  shift
done
[ -n "$out" ] && printf 'const BYTE %s[] =\n{\n    0\n};\n' "$name" > "$out"
exit 0
