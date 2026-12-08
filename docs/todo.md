# 할 일

아직 손대지 않은 작업. 시작할 때 해당 항목을 지우거나 별도 계획 문서로 옮긴다.

---

## 도구줄

주소줄 오른쪽 끝에 자리만 잡아 둔 단추 둘과 검색 막대의 남은 일. 셋 다 picell-gpui 에 구현이 있다 — 참고만 하고 이 앱의
구조(작업공간마다 두 판, 초점 판)에 맞춰 다시 짠다.

- **폴더 기록 펼침 단추** — 주소줄 구분선 바로 왼쪽의 ⌄([`ui::toolbar`](../src/ui/toolbar/mod.rs) 의 `folder-history`). 누르면
  폴더 기록 팝업 메뉴. 참고: picell-gpui `src/ui/address_bar/folder_menu.rs`
  - Kit `dropdown_menu_with_anchor(Anchor::TopRight)` — 주소줄 오른쪽 끝이라 단추 오른쪽 끝에 맞춰 왼쪽으로 펼친다
  - 같은 자리의 폴더(형제 — 지금 폴더에 체크)와 최근 폴더(지금 폴더는 뺀다). 이름이 겹치면 상위 폴더 이름을 덧붙여 가른다.
    최대 높이(picell-gpui 480px)를 넘으면 메뉴 안에서 굴린다
  - 메뉴를 여는 순간 이미 읽어 둔 목록만 쓴다 — 디스크를 읽지 않는다(끊긴 NAS 에서 메뉴가 멈추지 않게)
  - 먼저 필요한 것: 판의 이동 기록(뒤로·앞으로)과 최근 폴더 목록 — 지금 판 모델([`workspace::Panes`](../src/workspace/panes.rs))은
    위치만 든다. 기록을 판마다 둘지 작업공간마다 둘지 정한다
- **명령 팔레트 단추** — 구분선 오른쪽의 ⌘(`command-palette`). 모든 명령을 이름으로 찾아 실행하는 오버레이.
  참고: picell-gpui `src/ui/command_palette.rs`
  - 항목은 단축키 카탈로그(picell-gpui `shortcuts::catalog`)에서 파생한다 — 따로 관리할 목록이 없다. 행 오른쪽 키 힌트는
    라이브 키맵에서 읽어 사용자가 바꾼 키가 그대로 보인다
  - 실행은 "닫고 나서 다음 프레임에 디스패치" — 팔레트가 열린 채 보내면 포커스 컨텍스트가 팔레트라 컨텍스트에 묶인 액션이
    엉뚱한 데 떨어진다
  - 단축키 Ctrl+Shift+P·F1 (picell-gpui 기본값)
  - 먼저 필요한 것: 명령 카탈로그 — 지금 명령은 [`app::commands`](../src/app/commands.rs) 의 키 바인딩뿐이다
  - Kit 명령 팔레트(`gpui_component::command`) 검색칸의 돋보기는 Kit 기본 아이콘(손잡이 짧은 것)이다 — 도구줄과 맞추려면
    picell-gpui `assets::init_icons` 처럼 `set_icon_resolver` 로 `IconName::Search` 를 `AppIcon::Search`(손잡이 긴 돋보기)로 바꾼다
- **검색 막대 — 검색어로 거르기** — 지금은 펼쳐서 칸에 쓰기만 한다([`ui::toolbar::search_bar`](../src/ui/toolbar/search_bar.rs)).
  참고: picell-gpui `src/ui/address_bar/search.rs`
  - 검색어로 초점 판의 목록을 거른다(파일 목록이 목업이라 미뤘다)
  - Ctrl+F / ⌘F 로 펼치기 — 입력칸 밖일 때만
  - Enter 로 하위 폴더까지 찾기 — 막대 안 "하위 폴더" 칩(찾는 중·찾은 수를 보이고, 칩의 ✕ 는 결과만 접고 검색어는 남긴다)
  - 검색어의 주인 — 지금 막대는 창마다 하나라 작업공간 탭을 바꿔도 검색어가 남는다. 거르기를 붙일 때 작업공간·판마다로 옮길지 정한다
