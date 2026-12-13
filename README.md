# 실장님 (Siljangnim)

Muse 웹(https://muse.ai)을 윈도우 트레이에서 바로 여는 작은 비공식 클라이언트입니다.
A small unofficial Windows tray client that opens the Muse web app from your system tray.

> ⚠️ **비공식 앱입니다.** 이 앱은 Meta/Muse의 공식 앱이 아니며, Meta와 제휴·후원·승인 관계가 없습니다.
> Muse 웹 페이지를 윈도우 창에 띄워 주는 껍데기일 뿐이고, 로그인·대화·데이터는 전부 Muse 웹에서 처리됩니다.
>
> **Unofficial app.** Siljangnim is not an official Meta/Muse app and is not affiliated with,
> sponsored by, or endorsed by Meta. It only displays the Muse web page in a Windows window;
> sign-in, conversations, and data are handled entirely by the Muse web app.

## 기능 / Features

- 트레이 아이콘 상주 — 왼쪽 클릭으로 Muse 창 열기/숨기기 토글
- 우클릭 메뉴: 열기 / 새 창 열기 / 종료
- 창 안에서 Ctrl+Shift+N을 눌러도 새 채팅 창이 열림 (창마다 따로 닫힘)
- 외부 링크를 클릭하면 기본 브라우저로 열림 (Muse 내부 이동과 로그인은 창 안에서 유지)
- 파일 드래그 업로드 지원 (아바타 이미지, 채팅 첨부 등 — Tauri 기본 드래그 핸들러를 꺼서 웹페이지가 직접 받음)
- 메인 창 닫기(X)를 눌러도 종료되지 않고 트레이로 숨음
- 새 알림 추정 시 윈도우 알림 팝업 + 트레이 아이콘 배지(빨간 점)·툴팁에 개수 표시
- 한 번 로그인하면 로그인 상태가 앱 안에 저장되어 다음부터 바로 열림

- Lives in the system tray — left-click toggles the Muse window
- Right-click menu: Open / New window / Quit
- Ctrl+Shift+N inside a window also opens a new chat window (each closes independently)
- External links open in your default browser (Muse pages and sign-in stay in the window)
- Drag-and-drop file uploads work (avatar image, chat attachments — Tauri's native drag handler is disabled so the page receives drops)
- Closing the main window hides it to the tray instead of quitting
- Windows toast notification + tray badge when new messages are detected (estimated, see below)
- Sign in once; the session is kept inside the app

## 알림 감지의 한계 / Notification limitations

Muse 웹은 임베디드 웹뷰에 읽지 않은 메시지 수를 알려 주는 공개 API가 없습니다.
그래서 이 앱은 페이지 안에 감시 스크립트를 넣어 **추정**합니다.

- DOM에서 배지처럼 보이는 요소의 숫자를 읽음
- 페이지가 `Notification`을 띄우면 그걸 가로채 카운트함

따라서 알림이 늦거나, 놓치거나, 잘못 셀 수 있습니다. Muse 웹 구조가 바뀌면 감지가 깨질 수 있습니다.
정확한 알림이 필요하면 Muse 앱/웹의 공식 알림을 함께 켜 두세요.

There is no public API for unread counts, so the app estimates them by watching the page.
Alerts can be late, missed, or miscounted, and may break if the Muse web UI changes.

## 설치 / Install

### GitHub Releases (준비 중 / coming soon)

릴리스가 올라오면 [Releases](https://github.com/kywood/siljangnim-tray/releases)에서
설치 파일(`.exe`, NSIS)을 받을 수 있습니다.

### GitHub Actions 아티팩트 / Actions artifacts

지금은 [Actions](https://github.com/kywood/siljangnim-tray/actions)의 최신
"Build Windows app" 실행에서 `muse-tray-windows-installers` 아티팩트를 받아 설치할 수 있습니다.
(아티팩트 다운로드는 GitHub 로그인이 필요하고, 일정 기간 뒤 만료됩니다.)

1. 압축을 풀고 설치 파일(`.exe`)을 실행합니다.
2. SmartScreen 경고가 뜨면 **추가 정보 → 실행**을 누릅니다. (코드 서명이 없어서 그렇습니다.)
3. 설치 후 트레이 아이콘을 클릭하면 Muse 로그인 화면이 열립니다.
   아이콘이 안 보이면 작업표시줄 오른쪽 `^` 화살표를 눌러 보세요.

### Microsoft Store (준비 중 / coming soon)

스토어 등록을 준비 중입니다. 제출 절차는 [docs/STORE.md](docs/STORE.md) 참고.

## 직접 빌드 / Build from source

필요: Rust(stable), Node 20, Python 3(아이콘 생성용), 윈도우에서는 WebView2 런타임(대부분 기본 설치됨).
Requires Rust (stable), Node 20, Python 3 (icon generation), and the WebView2 runtime on Windows.

```bash
git clone https://github.com/kywood/siljangnim-tray.git
cd siljangnim-tray
python scripts/generate-icons.py   # 아이콘 생성 (저장소에는 텍스트 파일만 둠)
npm install
npm test        # 핵심 로직 단위 테스트 / unit tests for the core logic
npm run dev     # 개발 실행 / run in dev mode
npm run build   # NSIS 설치 파일 빌드 (윈도우에서 실행) / build the NSIS installer (on Windows)
```

핵심 로직(알림 배지 계산, 링크 도메인 판별, 새 창 라벨 등)은
`src-tauri/src/logic.rs`에 순수 함수로 분리되어 있고 단위 테스트가 붙어 있습니다.
The core logic (badge counting, link-domain decisions, window labels) lives in
pure functions in `src-tauri/src/logic.rs` with unit tests.

윈도우 설치 파일은 GitHub Actions(`.github/workflows/release.yml`)가 `windows-latest`에서 빌드합니다.
`v*` 태그를 푸시하면 릴리스 초안이 생성되고, 수동 실행(workflow_dispatch) 시 설치 파일과
스토어 제출용 MSIX가 아티팩트로 올라갑니다.

CI builds the Windows installer on `windows-latest`. Pushing a `v*` tag creates a draft
release; manual runs upload the installer and the Store MSIX package as artifacts.

## 기술 / Tech

- [Tauri 2](https://tauri.app) (Rust + WebView2)
- 트레이 상주, 알림 감시 스크립트 주입, 윈도우 토스트 알림

## 개인정보 / Privacy

이 앱은 자체 서버가 없고, 사용자 데이터를 수집·전송하지 않습니다.
자세한 내용은 [PRIVACY.md](PRIVACY.md) 참고.

The app has no server of its own and does not collect or transmit user data.
See [PRIVACY.md](PRIVACY.md).

## 기여 / Contributing

이슈와 풀 리퀘스트를 환영합니다. 알림 감지가 깨졌거나 기능 제안이 있으면
[Issues](https://github.com/kywood/siljangnim-tray/issues)에 남겨 주세요.

Issues and pull requests are welcome.

## 변경 내역 / Changelog

[CHANGELOG.md](CHANGELOG.md) 참고. 최신 버전은 v0.1.2입니다.

## 라이선스 / License

MIT — [LICENSE](LICENSE)
