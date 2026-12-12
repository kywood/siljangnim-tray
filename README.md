# 실장님 (muse-tray)

Muse 웹(https://muse.ai)을 윈도우 트레이에서 바로 여는 작은 비공식 클라이언트입니다.

> ⚠️ **비공식 앱입니다.** 이 앱은 Meta/Muse의 공식 앱이 아니며, Meta와 제휴·후원·승인 관계가 없습니다. Muse 웹 페이지를 윈도우 창에 띄워 주는 껍데기일 뿐이고, 로그인·대화·데이터는 전부 Muse 웹에서 처리됩니다.

## 기능

- 트레이 아이콘 상주 — 왼쪽 클릭으로 Muse 창 열기/숨기기 토글
- 우클릭 메뉴: 열기 / 종료
- 창 닫기(X)를 눌러도 종료되지 않고 트레이로 숨음
- 새 알림 추정 시 윈도우 알림 팝업 + 트레이 아이콘 배지(빨간 점)·툴팁에 개수 표시

## 알림 감지의 한계

Muse 웹은 임베디드 웹뷰에 읽지 않은 메시지 수를 알려 주는 공개 API가 없습니다.
그래서 이 앱은 페이지 안에 감시 스크립트를 넣어 **추정**합니다.

- DOM에서 배지처럼 보이는 요소의 숫자를 읽음
- 페이지가 `Notification`을 띄우면 그걸 가로채 카운트함

따라서 알림이 늦거나, 놓치거나, 잘못 셀 수 있습니다. Muse 웹 구조가 바뀌면 감지가 깨질 수 있습니다.
정확한 알림이 필요하면 Muse 앱/웹의 공식 알림을 함께 켜 두세요.

## 설치

### Microsoft Store (준비 중)

스토어 등록이 끝나면 여기서 받으실 수 있습니다. 제출 절차는 [docs/STORE.md](docs/STORE.md) 참고.

### GitHub Releases에서 설치 파일 받기

1. Releases에서 `.exe`(NSIS) 또는 `.msi`를 받습니다.
2. 실행하면 SmartScreen 경고가 뜰 수 있습니다 (코드 서명이 없어서 그렇습니다).
   **추가 정보 → 실행**을 누르면 설치됩니다.
3. 설치 후 트레이 아이콘을 클릭하면 Muse 로그인 화면이 열립니다.

## 개발 / 빌드

필요: Rust(stable), Node 20, 윈도우에서는 WebView2 런타임(대부분 기본 설치됨).

```bash
npm install
npm run dev     # 개발 실행
npm run build   # NSIS/MSI 설치 파일 빌드 (윈도우에서 실행)
```

윈도우 exe는 GitHub Actions(`.github/workflows/release.yml`)가 `windows-latest`에서 빌드합니다.
`v*` 태그를 푸시하면 릴리스 초안이 생성되고, 수동 실행(workflow_dispatch) 시 설치 파일과
스토어 제출용 MSIX가 아티팩트로 올라갑니다.

## 개인정보

이 앱은 자체 서버가 없고, 사용자 데이터를 수집·전송하지 않습니다.
자세한 내용은 [PRIVACY.md](PRIVACY.md) 참고. (스토어 제출 시 이 문서의 공개 URL이 필요합니다.)

## English

**Kim-siljang Tray** is an unofficial Windows tray client that opens the Muse
web app (https://muse.ai) in a popup window. It is **not** an official
Meta/Muse app and is not affiliated with or endorsed by Meta. Left-click the
tray icon to toggle the window; right-click for Open/Quit. Closing the window
hides it to the tray. New-message alerts are estimated by watching the page
for badge-like elements, so they can be late or missed. See the Korean
sections above for install and build instructions.

## 라이선스

MIT — [LICENSE](LICENSE)
