# 변경 내역 / Changelog

## v0.1.3 (2026-12-13)

- 외부 링크가 여전히 안 열리던 문제 수정. opener 플러그인이 기본으로
  주입하는 링크 클릭 스크립트가 `target="_blank"` 클릭을 가로채고
  권한 없는 IPC 호출로 넘겨 클릭이 조용히 사라지고 있었음.
  주입 스크립트를 끄고, 네이티브 새 창/이동 요청을 Rust 핸들러가
  받아 기본 브라우저로 열도록 함. 원격 페이지에 IPC 권한은 주지 않음
- External links really open in the default browser now. The opener
  plugin's injected click handler was cancelling `target="_blank"`
  clicks and calling an IPC command the remote page has no capability
  for, so clicks silently did nothing. The injected handler is now
  disabled; native new-window/navigation requests are routed by the
  Rust handlers instead. No IPC grant is given to the remote page.

## v0.1.2 (2026-12-13)

- 창 왼쪽 하단에 작은 버전 표시 추가 (예: `v0.1.2`).
  반투명하고 클릭을 막지 않으며, Muse 페이지에만 표시됨.
  버전은 빌드 정보에서 가져와 실제 설치 버전과 항상 일치
- Version label added to the window's bottom-left corner
  (e.g. `v0.1.2`): translucent, click-through, Muse pages only.
  Taken from the build metadata, so it always matches the
  installed version.

## v0.1.1 (2026-12-13)

v0.1.0 이후 수정·기능을 모은 릴리스입니다.

- 새 창 열기: 트레이 우클릭 메뉴 "새 창 열기"와 창 안 Ctrl+Shift+N 단축키.
  창마다 다른 채팅을 열어둘 수 있고, 알림 배지는 창별 추정치의 최대값으로 표시
- 외부 링크 수정: Muse 웹의 링크 카드를 클릭하면 기본 브라우저로 열림
  (이전에는 새 창 요청이 무시되어 아무 반응이 없었음).
  Muse 내부 이동과 Google/Meta 등 로그인은 창 안에서 유지
- 파일 드래그 업로드 수정: 아바타 이미지·채팅 첨부를 드래그로 올릴 수 있음
  (Tauri 기본 드래그 핸들러가 웹페이지보다 먼저 가로채던 문제)
- MSI 설치 파일 추가: 제품명 영문 Siljangnim, WiX en-US
  (창 제목·트레이 이름은 "실장님" 그대로)
- 핵심 로직(알림 배지 계산, 링크 도메인 판별, 새 창 라벨 등)을
  `src-tauri/src/logic.rs` 순수 함수로 분리하고 단위 테스트 추가.
  실행: `npm test` 또는 `cargo test --manifest-path src-tauri/Cargo.toml`

- New window: tray menu "새 창 열기" and Ctrl+Shift+N inside a window.
  Each window can hold a different chat; the tray badge shows the maximum
  per-window unread estimate.
- External links now open in the default browser instead of doing nothing.
  Muse pages and sign-in (Google/Meta/etc.) stay inside the window.
- Drag-and-drop uploads (avatar image, chat attachments) now reach the page.
- MSI installer added (English product name "Siljangnim", WiX en-US;
  window title and tray name remain "실장님").
- Core logic extracted to pure functions in `src-tauri/src/logic.rs`
  with unit tests. Run: `npm test`.

## v0.1.0 (2026-12-13)

- 첫 공개 릴리스. 트레이 아이콘 클릭으로 Muse 웹 창 열기/숨기기,
  새 알림 추정 시 윈도우 알림 + 트레이 배지, NSIS 설치 파일, MSIX 패키지
- First public release. Tray icon toggles the Muse web window,
  Windows toast + tray badge on estimated new activity,
  NSIS installer and MSIX package.
