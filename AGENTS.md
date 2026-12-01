# PiCell Commander — 에이전트 작업 지침

규칙 원문은 [CLAUDE.md](CLAUDE.md) 다. 코드를 바꾸기 전에 읽는다 — 특히 "탭 시스템" 절의 불변식과 "포크" 절.

- 대화·커밋 메시지는 한국어.
- 검증은 `cargo check`·`cargo clippy --all-targets`·`cargo test` 경고 0, 반대 OS 는 `scripts\check-mac.ps1`.
- UI 변경은 앱을 띄워(`scripts\drive.ps1`) 확인하고 사용자 확인 전에는 커밋하지 않는다.
