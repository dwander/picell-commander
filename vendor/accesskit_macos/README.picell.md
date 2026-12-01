# 왜 벤더링했나

`accesskit_macos` 0.26.3 을 crates.io 에서 그대로 복사한 뒤 `src/subclass.rs` 의
`SubclassingAdapter::drop` 한 곳만 고쳤다 (원본 diff: `git log -p -- vendor/accesskit_macos`).

- 원본은 어댑터가 해제될 때 contentView 의 isa 를 **조건 없이** 생성 시점 클래스로 되돌린다.
- 터치바 달린 Mac 에서는 앱이 활성화되면 AppKit 의 터치바 파인더가 창 contentView 에 KVO 를
  걸어 isa 를 `NSKVONotifying_…` 로 한 겹 더 바꾼다. 신호등 닫기로 창이 닫히면 gpui 가 어댑터를
  해제 → isa 를 plain `NSView` 로 덮어써 KVO 장부가 어긋남 → 다음 CA 커밋에서 파인더가
  `removeObserver` 하다 `NSRangeException` → abort. (⌘Q 는 그 커밋 전에 프로세스가 끝나 안 났다.)
- 수정: **현재 isa 가 우리가 심은 서브클래스일 때만** 되돌린다 — KVO 자신이 지키는 규칙과 같다.

`Cargo.toml` 의 `[patch.crates-io]` 가 이 디렉터리를 물린다. gpui 가 accesskit_macos 를 올리면
같은 버전을 다시 복사하고 이 패치를 얹는다. 업스트림에 PR 을 보내 반영되면 이 디렉터리와 patch 를 지운다.
