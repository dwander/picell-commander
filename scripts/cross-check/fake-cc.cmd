@echo off
rem 교차 체크용 가짜 C/C++ 컴파일러 — `-o 파일` 로 받은 출력만 빈 파일로 만든다.
rem `cargo check` 는 링크하지 않으니 C 의존(ring·rav1e·sqlite 등)의 오브젝트가 진짜일 필요가 없다.
rem 이걸로 대상 OS 의 C 컴파일러 없이 Rust 쪽(앱의 반대 OS cfg 코드)을 타입 검사한다 — scripts\check-mac.ps1.
setlocal
:next
if "%~1"=="" exit /b 0
if "%~1"=="-o" (
  type nul > "%~2"
  shift
)
shift
goto next
