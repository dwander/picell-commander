@echo off
rem 교차 체크용 가짜 아카이버 — `ar <동작> <아카이브> <오브젝트>...` 의 아카이브만 빈 파일로 만든다(fake-cc.cmd 짝).
if not "%~2"=="" type nul > "%~2"
exit /b 0
