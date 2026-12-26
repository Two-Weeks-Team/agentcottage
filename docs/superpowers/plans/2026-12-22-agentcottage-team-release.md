# AgentCottage 공동 개발과 공개 준비 계획

> MacLounge와 함께 추진하는 20주 기본 계획(AC01–AC07)과 두 가지 선택 실험(AC08–AC09)이다. 주차는 예상 소요 기간이며 출시일은 정하지 않았다.

**목표** 팀의 역할과 제한된 기억을 바탕으로 승인된 작업만 한 번 시작하고 확인된 결과를 넘긴다.

**구조** 기존 역할·배정·실행 원장을 재사용한다. 등록된 작업을 통제하는 CLI가 유일한 실행 시작점이며, 관찰자는 독립적으로 효과를 대조한다.

**기술** Rust edition 2024, rusqlite, SQLite, serde, SHA-256. 기존 루트 패키지 agent-collaboration-baseline을 유지한다.

**기준** 이 파일의 공동 제품 규격과 루트 AGENTS.md를 함께 적용한다. 2026-12-22 기획안 · 기준 커밋 `6f185a7aa65f29d5f5d0a58971915787ad2af6d1`. 모든 체크박스는 미실행 상태다.

## 공통 원칙

공동 비전을 따른다. 역할과 책임 → 기억과 출처 → 실행과 검증 순서로 쌓는다. 음성은 마지막 단계다. 실험·릴리스·외부 게시에 필요한 실제 환경과 권한은 기획만으로 부여되지 않는다.

이 문서에서 제시한 필드, 명령, 시험명, 새 파일, 버전 조합은 구현 목표다.

## 우선 검토할 위험

- 이전 담당자의 늦은 응답이 신규 승인으로 보임 → AC02.3에서 회귀 시험
- 정정과 원문 접근권 회수가 겹침 → AC03.2에서 회귀 시험
- 저장 후 종료로 실제 결과가 불명확함 → AC04.3에서 회귀 시험
- 실행 중 인계할 때 두 사람이 점유함 → AC05.2에서 회귀 시험
- 프로필 경계를 넘는 절차 가져오기 → AC05.3에서 회귀 시험

## 전체 순서

| 주차 | 목표 | 먼저 병합 | 다음 병합 | 공개·판정 기준 |
|---|---|---|---|---|
| 1–2주 | 처음 온 기여자가 직접 실행한다 | AC01 공개 기여 절차와 Rust 재현 시험 | ML01 Mac과 iPhone 개발 환경 재현 | 기여 안내와 이슈 양식, 오프라인 실행 기록을 공개할 준비를 한다. |
| 3–4주 | 누가 무엇을 맡는지 정한다 | AC02 역할과 권한의 경계 | ML02 질문·지시·승인 의도 구분 | 한국어 의도 시험과 역할 제약을 첫 외부 기여 후보로 정리한다. |
| 5–6주 | 왜 날짜가 바뀌었는지 설명한다 | AC03 프로젝트 기억과 변경 이력 | ML03 팀 대화에서 근거와 정정 확인 | 개인 기록 없이 다른 개발자도 재현할 수 있는 정정·철회 사례를 준비한다. |
| 7–9주 | iPhone에서 결정하고 Mac에서 확인한다 | AC04 시험 문서 실행과 독립 검증 | ML04 iPhone 승인과 Mac 실행 연결 | 첫 내부 종단 시연을 녹화한다. 외부 공유 전 합성 데이터와 계정 가림을 확인한다. |
| 10–12주 | 다른 담당자가 이어받는다 | AC05 담당자 교체와 명시적 인계 | ML05 팀 인계 화면과 소스 프리뷰 | 소스 프리뷰 후보를 묶는다. 두 저장소의 SHA와 호환되는 작업 규격을 함께 고정한다. |
| 13–16주 | 실제 에이전트 두 개로 가치를 검증한다 | AC06 실제 에이전트 연결과 취소 | ML06 선제 제안과 내부 베타 평가 | 안전성·사용성·품질 기준을 통과한 범위만 내부 베타 후보로 표시한다. |
| 17–20주 | 설치하고 되돌릴 수 있게 만든다 | AC07 CLI 배포와 데이터 복구 | ML07 Mac 앱과 iPhone 시험 배포 | 배포 조건을 충족한 산출물만 공개 후보로 올린다. 서명·TestFlight·업로드는 별도 실행 단계다. |
| 후속 A | 시험 앱에서 한글 저장을 검증한다 | ML08 한글 입력과 저장을 관찰할 시험 앱 | AC08 DeskDive로 제한된 앱 저장 검증 | 독립 검증을 통과한 앱과 버전만 실험 지원 목록에 표시한다. |
| 후속 B | 두 번째 Mac과 로컬 AI를 따로 평가한다 | AC09 두 Mac 사이의 안전한 인계 | ML09 MLX 기반 한국어 요약과 선제 제안 | 기본 기능을 유지하고, 검증을 마친 확장만 명시적으로 켤 수 있게 한다. |

같은 행의 두 항목은 각각 독립된 PR이다. 후속 A와 B는 기본 배포의 선행 조건이 아니다. 후속 B의 두 PR은 앞뒤 의존성이 없다.

## 공동 제품 규격

**첫 사용 장면**　Mac에서 “납기가 언제야?”라고 물으면 출처와 날짜만 답한다. “일정 초안을 고쳐 줘”는 제안을 만든다. 조사자와 검수자가 22일에서 27일로 바뀐 근거를 정리한다. “좋아”만으로는 문서를 바꾸지 않는다. iPhone에서 대상과 변경 내용을 확인한 사람이 최신안을 직접 승인하면 Mac이 격리된 시험용 schedule.md 한 개를 갱신한다. 결과를 따로 읽어 확인한 뒤 후임자가 남은 일을 인수한다. 고객에게 메일을 보내거나 앱을 배포하지 않는다.

**의도와 권한**　현재 대화방·발화자·바로 앞 질문·진행 중인 업무·승인 요청 번호를 대조한다. “이거 왜 이렇게 했어?”는 설명, “이렇게 하면 어때?”는 탐색, “수정해”는 작업 요청, “그대로 진행해”는 해당 안 검토, “좋네”는 평가, “나중에”는 보류, “취소해”는 해당 요청 취소, “알아서 해”는 기존 허용 범위 내 위임이다. 한 대상이면 맥락을 유지하고 둘 이상이면 차이 한 가지만 질문한다. 모델이 제시한 의도는 실행권을 만들지 않는다.

**업무 경계**　공동 업무의 역할·근거 버전·시작·점유·비용·인계·완료는 AgentCottage의 Rust 원장 한 곳에서 확정한다. MacLounge는 기존 페어링과 동의, 철회, 알림, 방별 표시를 맡는다. 두 저장소의 SQLite 파일을 공유하지 않는다. MacLounge 단독 모드는 그대로 유지한다. 공동 모드는 기본 비활성이며, 두 버전이 맞지 않거나 연결이 끊기면 공동 쓰기를 보류한다. 단독 실행기로 전환하지 않는다.

**규격 v1 제안**　AC03.3에서 계약 파일을 만들고 ML03.1에서 같은 시험 자료의 SHA를 고정한다. Mac에서 확인한 CLI를 자식 프로세스로 시작해 전용 표준 입출력으로 한 줄에 JSON 객체 하나를 주고받는다. 다른 기기에는 기존 등록과 인증을 거친 Mac 앱만 연결한다. 프로토타입은 하나의 등록된 절차와 합성 자료만 다룬다.

| 항목 | v1에서 고정할 값 |
|---|---|
| 식별 | schema = team.v1, project_id, room_id, case_id, request_id, operation_id는 문자열이다. revision과 assignment_epoch는 양의 정수다. |
| 동작 | action은 inspect, prepare, decide, status, cancel로 제한한다. AC05가 추가하는 handoff_offer, handoff_accept, import_skill은 두 쪽이 해당 능력을 확인했을 때만 사용한다. |
| 범위 | actor_id, device_id, role_id, target_id, source_digest, target_digest, draft_digest, expires_at을 검증한다. 해시는 소문자 SHA-256, 시각은 UTC로 표기한다. 실제 신원은 연결에서 확인한다. |
| 동의 | decision은 approve, reject, revoke 중 하나로 decide에만 보낸다. 만료와 권한 재검사를 통과한 명시적 동의만 사용한다. iPhone에서 승인하면 10초 동안 철회할 수 있다. 이 시간이 지나면 승인한 iPhone의 같은 세션에서 5초 안에 해당 승인이 여전히 유효한지 자동으로 확인한다. 이 확인은 새 승인을 부여하지 않는다. 미확인·철회는 시작 불가다. |
| 효과 | operation_id는 업무 한 번의 논리적 효과를 식별한다. 재전송과 인계에도 유지하며 같은 ID의 다른 본문은 거부한다. 실행 중인 대상의 새 ID 우회도 막는다. 승인 후 근거·담당·기기·대상이 바뀌면 새 검토가 필요하다. |
| 결과 | prepared → awaiting_decision → pending_undo → ready → started → verifying → verified. 동의와 철회 창은 MacLounge에서 관리하고 실제 시작은 AgentCottage가 단독으로 확정한다. 거부 denied, 사전 보류 held, 이미 시작했으나 불명확한 unknown을 분리한다. |
| 복구 | status로만 조회하고 이전과 같은 영수증을 반환한다. unknown은 독립 판독 전까지 같은 대상의 실행을 계속 잠근다. 취소가 이미 완료된 변경을 되돌렸다고 표시하지 않는다. |

### 검증 묶음과 중단 조건

1. **문서 12건**　정상, 같은 ID 재전송, 저장 뒤 응답 유실 후 판독 성공은 각 효과 1회다. 거절·철회·구버전·권한 만료·대상 변조·다른 기기·권한 회수는 각 0회다. 출처 충돌은 시작 전 보류이고, 저장 후 판독 불능은 미확인이다. 영구히 확인되지 않으면 재시작 후에도 잠근다.
2. **iPhone 8종 × 2경로**　정상·거절·철회·r1 지연 승인·확인 전 단절·재전송·저장 뒤 응답 유실·관찰자 중단을 USB와 같은 Wi-Fi에서 각각 검증한다. 정상과 재전송은 각 1회다. 응답 유실은 재실행 없이 판독하고 관찰자 중단은 완료 표시를 금지한다. 나머지는 0회다. 폰에 남은 대기 카드, 실제 저장 수와 원장 ID를 함께 본다.
3. **사용성·효용**　첫 사용 5명 중 4명 이상이 도움 없이 앱 실행 후 3분 이내 첫 안전한 업무를 배정해야 한다. 설치·권한 설정 시간은 별도다. 공개 개발 예시와 다른 10쌍에서 같은 자원으로 순서를 교차한다. 시간 감소율은 1 − 팀 실개입 시간 중앙값 ÷ 수동 실개입 시간 중앙값이다. 20% 이상 감소, 올바른 완료 수 유지 이상, 총비용 비증가가 동시에 필요하다. 분모가 0이거나 참가자·증거·비용이 빠지면 미판정이다. 이 소규모 결과로 장기 역할의 효과를 일반화하지 않는다.
4. **실험 분리**　기존 M2는 AI가 네 역할을 수행한 두 Mac의 단일 파일 변경 1회다. GUI 저장, 사람의 노력, 실환경 단절, ACP·MCP·MLX 성능을 입증하지 않는다. 개발용 모의 실행과 실제 실행, 앱 화면과 영수증, 절차 실패와 정상 거절을 별도로 센다.
5. **공통 중단**　범위 밖 실행·무단 전송·중복 효과·허위 완료가 한 건이라도 있으면 다음 공개 단계를 중단한다. 신규 시작을 끄고 미확인 작업은 보존한다. 재시도 전에 독립 판독과 원인 수정, 같은 실패 조건의 재시험을 요구한다.

## 작업과 병합 규칙

- 각 AC 또는 ML 번호가 하나의 저장소 마일스톤이며 PR 한 개와 대응한다. 각 소수점 번호가 테스트를 포함한 커밋 한 개다. 기존 M1–M5, 연구 PR, 기존 제출물은 이 번호로 바꾸지 않는다.
- 한 명이 주 5일 중 4일을 구현·시험에, 1일을 문서·외부 기여에 쓴다는 가정이다. 기본 20주에는 구현·검증 80일과 문서·외부 활동 20일을 잡았다. 외부 심사와 모집 대기는 별도다. 8·9번 확장은 별도 일정이다.
- 해당 저장소 최신 main에서 분기한다. 선행 PR 병합 후 SHA와 호환표를 갱신한다. 각 태스크는 한 번 검토 가능한 단위로 테스트, 구현, 필요 문서를 함께 커밋한다. 검토 중 문제는 해당 태스크에 반영한다. 이미 배포된 결함은 별도 패치로 추적한다.
- PR 본문에 사용자 행동, 변경과 제외 범위, 두 저장소 SHA, 실패 재현·통과 명령, 기기·OS·빌드, 시험 수, 증거 경로, 미실행 사유, 외부 이슈, 비활성화·복구 방법을 적는다. 개인 경로·원문·계정·키·실사용 기록은 제외한다.
- 마일스톤 브랜치에 필수 검사와 독립 검토를 모은다. 검토한 head가 바뀌면 영향받은 시험을 다시 한다. 병합 후 main에서 검사 결과와 포함 파일을 확인한다. 검사 시작 차단과 시험 실패를 구분한다. 미실행은 통과로 세지 않는다.
- 같은 주차의 두 PR도 별도 병합한다. 소비자가 새 계약을 읽지 못하면 기능을 끄고 이전 지원 조합으로 돌아간다. 새 스키마 DB를 구버전에 직접 열지 않는다. UI 기능을 끄더라도 원장과 실행 차단 기록은 유지한다.
- 검증 기록은 마일스톤/커밋 SHA/시험명 단위로 보관한다. 공개용에는 합성 데이터와 정제된 요약만 둔다. 같은 버전과 조건의 검증은 재사용하고 재시험 이유를 명시한다. 마일스톤의 통과와 실제 외부 공개 권한은 별개다.

## 첫 외부 기여와 PR 운영

외부 기여는 별도 후보이며 아래 AgentCottage 이슈 27개에 포함하지 않는다.

**외부 첫 후보**　[HAPI #2943](https://github.com/tiann/hapi/issues/2943) · [기여 지침](https://github.com/tiann/hapi/blob/main/CONTRIBUTING.md) · [저장 정책](https://github.com/tiann/hapi/blob/9f778c86f443a5c3329d781e57b13455a1ce47e0/ios/Packages/HapiKit/Sources/HapiClient/Settings/SessionListOrderPrefs.swift) · [현재 상태 설정](https://github.com/tiann/hapi/blob/9f778c86f443a5c3329d781e57b13455a1ce47e0/ios/Hapi/Features/Sessions/SessionListModel.swift#L641-L644)

제보자가 상태 필터를 2주 동안 10–20번 다시 선택했다고 보고했다. 기존 구현에 목록을 숨기는 필터는 홈 화면에서만 유지한다는 설계 설명이 있다. 먼저 상태만 저장하는 예외와 허브·네임스페이스의 적용 범위를 확인한다. 적용 범위가 수용될 경우 아래 두 커밋을 외부 저장소의 **PR 한 개**에 묶는다. 거절되거나 같은 PR이 있다면 중복 제출하지 않는다. 자체 54개 태스크 수와 별도로 센다.

- [ ] **기여 1.1**　선택한 상태를 다시 불러온다. 기존 SessionListOrderPrefs의 UserDefaults 주입 방식을 참고한다. 제안 파일은 ios/Hapi/Features/Sessions/SessionListStatusPrefs.swift다. 미설정과 알 수 없는 값은 전체 표시로 복귀하고 기기·읽지 않음 필터는 저장하지 않는다. ios/HapiTests/SessionListFilterTests.swift에 testStatusPreferenceRoundTrip을 먼저 둔다. 비어 있는 테스트 저장소에서 실패를 확인한 뒤 구현하고 같은 시험을 통과시킨다. 커밋 `feat(ios): persist only the chosen session status`.
- [ ] **기여 1.2**　ios/Hapi/Features/Sessions/SessionListModel.swift의 초기값, setStatus와 필터 지우기를 연결한다. 같은 시험 파일에 testHomeRestoresAndClearsStatus를 먼저 추가한다. 화면을 두 번 생성해 Active Only가 유지되고 초기화와 허브 전환은 합의한 범위를 지키는지 확인한다. 커밋 `fix(ios): restore and clear the session status on home`.
- [ ] HAPI 전용 체크아웃에서 아래 범위를 실행한다. 두 새 시험과 기존 필터 시험 모두 실제로 실행돼야 한다. iPhone 실기기 시험 빌드에서 종료·재실행·전체 선택을 재현한다. AI로 코드를 생성했다면 모델, 변경 범위, 실측 확인 사항을 기술한다. 외부 발송과 제출은 별도다.

```sh
xcodebuild test -project ios/Hapi.xcodeproj -scheme Hapi \
  -destination "platform=iOS Simulator,id=$TEST_SIM_UDID" \
  -only-testing:HapiTests/SessionListFilterTests
```

**후속 후보**　ML04에서 응답 유실이 재현되면 LangChain의 쓰기 재시도 문제에 호출·효과 수를 제공한다. AC05에서는 Deep Agents의 SQLite 실제 재시작과 기존 인메모리 제안이 겹치는지 먼저 확인한다. 시험 도구만 겹치는 경우 새 PR을 만들지 않는다. DeskDive와 MLX는 자체 시험에서 재사용 가능한 근거가 생길 때까지 후보로 둔다.

### PR 본문 초안

- [ ] 이 마일스톤으로 사용자가 할 수 있는 일과 지원하지 않는 경우를 한 문장씩 작성한다.
- [ ] 3개 태스크 ID와 커밋 SHA, 적용한 상대 저장소 SHA, 계약 버전, 설정 기본값을 명시한다.
- [ ] 재현 명령, 수정 전 결과, 수정 후 결과, 미실행 범위와 이유를 기록한다. 모의 시험·실기기·사용자 관찰을 별도 행으로 남긴다.
- [ ] 공개 예제에 계정 정보, 원문, 로컬 절대 경로, 권한 자료가 없는지 확인한다.
- [ ] 되돌릴 버전과 진행 중 실행·미확인 기록의 처리 방법, 후속 과제를 적는다.

### 다음 버전 운영

* 공동 계획서는 구현에 앞서 별도 문서 PR로 반영한다. AC01.1에서는 이 파일을 새로 추가하지 않는다. 이어지는 마일스톤 변경은 해당 PR에서 같은 파일을 갱신한다. 새 PR이나 태스크를 만들기 위해 이미 끝난 동작을 다시 구현하지 않는다.
* 12주 소스 프리뷰는 두 SHA와 검증용 자료를 고정한 조합이다. 외부 기여를 열기 전에 권리 범위를 확인한다. 16주 내부 베타는 사람과 실제 제공자를 포함한 검증 결과가 있어야 한다. 20주 배포 후보에는 새 설치, 업데이트, 복구, 서명과 배포 채널 확인이 필요하다. 외부 권한이 없으면 미서명 후보에서 멈춘다.
* 버전 후보는 기존 0.1.0 계열과 충돌 여부를 확인한 뒤 각각 0.2.0-alpha.1, 0.2.0-beta.1, 0.2.0-rc.1로 제안한다. 두 제품의 앱 버전·빌드·커밋은 별도 기록한다. 실제 TestFlight 표기는 docs/RELEASE.md에 맞게 숫자 버전과 빌드를 사용한다. 마일스톤마다 버전을 배포할 필요는 없다.
* 기존 AgentCottage M3의 안내·이전 조건은 AC05와 ML05에서, M4의 세 조건 비교는 별도 연구에서 다룬다. M5 배포는 AC07과 ML07에서 지원 조합마다 판정한다. 기존 MacLounge M3 설치 검증, M4 외부망, M5 추천 검증의 상태는 자동 변경하지 않는다. 기존 연구 PR은 별도로 관리한다.
* 기존 설계의 16주 일정에 MacLounge의 공동 의도 해석, 양쪽 호환, 실기기와 설치 검증을 추가했다. DeskDive, 두 번째 Mac, MLX는 기본 일정의 선행 조건에서 분리했다. 후속 후보는 Tailscale의 등록 및 철회 검증, 개인 규칙과 시각적 편집, iPad·Android 연동, 마지막으로 음성이다.

## 공통 시험 환경

저장소 루트에서 rustfmt와 Clippy가 설치된 Rust 2024 지원 도구와 C 컴파일러를 준비한다. 각 테스트 이름은 통합 시험 파일 최상위에 선언한다.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --features v16-negative-controls --test v16_negative_controls
```

각 태스크는 RED → 구현 → GREEN → 커밋 순서다. 시험 이름은 새로 추가할 대상으로, 0개 실행·수집 실패·의존성 오류는 의도한 실패가 아니다. 계약과 시험 경계부터 선언한 다음 검증한다. 정상 기능이 이미 있으면 기존 구현을 보존하고 회귀 시험을 추가한다. 실기기·성능·독립 검증은 명령 통과와 별도로 남긴다.

## AgentCottage 구현 계획

마일스톤을 열면 연결된 이슈 세 개를 볼 수 있다. 아래 제목과 브랜치는 향후 구현 PR에 사용할 제안이다. 각 이슈는 시험을 포함한 커밋 한 개에 대응한다.

| 마일스톤 | 주차 | 선행 병합 | 브랜치 | PR 제목 |
|---|---|---|---|---|
| [AC01](https://github.com/Two-Weeks-Team/agentcottage/milestone/1) | 1–2주 | – | ac01-prepare-public-rust-contributor-path | [AC01] prepare the public Rust contributor path |
| [AC02](https://github.com/Two-Weeks-Team/agentcottage/milestone/2) | 3–4주 | AC01 | ac02-bind-team-roles-verified-capabilities | [AC02] bind team roles to verified capabilities |
| [AC03](https://github.com/Two-Weeks-Team/agentcottage/milestone/3) | 5–6주 | AC02 | ac03-scope-project-memory-and-revision | [AC03] scope project memory and revision history |
| [AC04](https://github.com/Two-Weeks-Team/agentcottage/milestone/4) | 7–9주 | AC03 | ac04-execute-one-scoped-document-change | [AC04] execute one scoped document change with readback |
| [AC05](https://github.com/Two-Weeks-Team/agentcottage/milestone/5) | 10–12주 | AC04, ML04 | ac05-transfer-only-accepted-work-and | [AC05] transfer only accepted work and evidence |
| [AC06](https://github.com/Two-Weeks-Team/agentcottage/milestone/6) | 13–16주 | AC05, ML05 | ac06-qualify-read-only-acp-agents-for | [AC06] qualify read-only ACP agents for team tasks |
| [AC07](https://github.com/Two-Weeks-Team/agentcottage/milestone/7) | 17–20주 | ML06 | ac07-prepare-verifiable-cli-release-candidate | [AC07] prepare a verifiable CLI release candidate |
| [AC08](https://github.com/Two-Weeks-Team/agentcottage/milestone/8) | 후속 A | ML08, AC04 | ac08-verify-single-scoped-gui-save | [AC08] verify a single scoped GUI save via DeskDive |
| [AC09](https://github.com/Two-Weeks-Team/agentcottage/milestone/9) | 후속 B | AC05, AC06 | ac09-qualify-recovery-across-two-mac | [AC09] qualify recovery across two Mac hosts |

## AC01 · 공개 기여 절차와 Rust 재현 시험 · 1–2주

[마일스톤 AC01](https://github.com/Two-Weeks-Team/agentcottage/milestone/1) · 기본

- **예정 PR**　[AC01] prepare the public Rust contributor path
- **선행**　–
- **완료 조건**　권리 검토 내역, 합성 입력의 예상 결과와 CI 실행 기록이 있어야 한다. 라이선스가 미확정이면 재배포와 코드 기여 모집을 보류한다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC01.1](https://github.com/Two-Weeks-Team/agentcottage/issues/68) | `docs/public-scope.md`, `CONTRIBUTING.md`, `tests/public_scope.rs` | 없음 | 권리와 공개 범위 정리 |
| [AC01.2](https://github.com/Two-Weeks-Team/agentcottage/issues/69) | `fixtures/deadline-v1.json`, `docs/quickstart.md`, `tests/fixtures/deadline-v1.sha256`, `tests/deadline_fixture.rs` | 없음 | 합성 납기 사례 고정 |
| [AC01.3](https://github.com/Two-Weeks-Team/agentcottage/issues/70) | `.github/workflows/verify.yml`, `.github/ISSUE_TEMPLATE/reproduction.yml`, `tests/public_checks.rs` | `docs/quickstart.md` | 첫 기여자의 검증 경로 |

<a name="ac01-1"></a>

### AC01.1 · 권리와 공개 범위 정리

**인터페이스**　Cargo.toml, 기존 문서·코드의 출처 → docs/public-scope.md의 path, owner, license, publish 표

- [ ] `tests/public_scope.rs`에 `public_scope` 시험을 작성한다. 권리 미확정 샘플은 배포 목록에서 빠지고 허용 목록에는 출처·저작권 표시가 모두 있어야 한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test public_scope public_scope -- --exact
```

- [ ] MacLounge의 MIT를 우선 후보로 검토한다. 권리자와 제외 자료를 확인한 뒤에만 LICENSE를 넣는다. 미확정 시 결정 기록만 커밋하고 재배포·코드 기여 모집을 보류한다. publish = false를 유지한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- docs/public-scope.md CONTRIBUTING.md tests/public_scope.rs
# 권리 검토를 마치고 라이선스를 확정해 LICENSE를 생성한 경우에만 다음 줄의 주석을 해제한다.
# git add -- LICENSE
git diff --cached --check
git commit -m "docs: document licensing and evidence boundaries"
```

<a name="ac01-2"></a>

### AC01.2 · 합성 납기 사례 고정

**인터페이스**　기존 demo 명령, 새 빈 DB → case_id=due-01, r1=2026-12-22, r2=2026-12-27

- [ ] `tests/deadline_fixture.rs`에 `deadline_fixture` 시험을 작성한다. 빈 DB에서 기존 데모의 효과는 2건이다. 새 합성 자료의 날짜를 하나만 바꾸면 고정값 검사가 실패한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test deadline_fixture deadline_fixture -- --exact
```

- [ ] 기존 데모의 모의 효과 2건을 먼저 확인한다. 별도 due-01 자료에 입력 2판과 기대 상태를 기록하고 SHA-256을 고정한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- fixtures/deadline-v1.json docs/quickstart.md tests/fixtures/deadline-v1.sha256 tests/deadline_fixture.rs
git diff --cached --check
git commit -m "test: freeze the revised deadline example"
```

<a name="ac01-3"></a>

### AC01.3 · 첫 기여자의 검증 경로

**인터페이스**　기여 문서와 Cargo.lock → verify 작업의 fmt, clippy, locked tests 및 거부 대조 시험 결과

- [ ] `tests/public_checks.rs`에 `public_checks` 시험을 작성한다. pull_request에서 잠금 파일 검증이 호출되고 필수 검사 하나를 제거한 시험 구성은 거부된다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test public_checks public_checks -- --exact
```

- [ ] 거부돼야 하는 입력도 확인한다. CI는 읽기 권한만 쓰고 키와 개인 기록을 요구하지 않는다. 이슈에는 합성 재현법·기대값·실제값·버전을 받는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- .github/workflows/verify.yml .github/ISSUE_TEMPLATE/reproduction.yml docs/quickstart.md tests/public_checks.rs
git diff --cached --check
git commit -m "ci: check the locked Rust baseline on pull requests"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC02 · 역할과 권한의 경계 · 3–4주

[마일스톤 AC02](https://github.com/Two-Weeks-Team/agentcottage/milestone/2) · 기본

- **예정 PR**　[AC02] bind team roles to verified capabilities
- **선행**　AC01
- **완료 조건**　조사자·검수자·실행자·관찰자가 각자의 허용된 동작만 수행한다. 역할을 변경하거나 권한을 철회하면 기존 실행권이 효력을 잃는다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC02.1](https://github.com/Two-Weeks-Team/agentcottage/issues/71) | `src/team.rs`, `fixtures/roles-v1.json`, `tests/team_roles.rs` | `src/lib.rs` | 역할별 책임과 금지 사항 |
| [AC02.2](https://github.com/Two-Weeks-Team/agentcottage/issues/72) | 없음 | `src/team.rs`, `src/appointment.rs`, `tests/team_roles.rs` | 연결 상태와 예산에 맞춘 배정 |
| [AC02.3](https://github.com/Two-Weeks-Team/agentcottage/issues/73) | 없음 | `src/appointment.rs`, `src/team.rs`, `tests/team_roles.rs` | 역할 변경과 권한 철회 |

<a name="ac02-1"></a>

### AC02.1 · 역할별 책임과 금지 사항

**인터페이스**　RoleSpec → RolePolicy(role_id, purpose, allow, deny, budget_id) 및 permits(action) -> bool

- [ ] `tests/team_roles.rs`에 `role_policy` 시험을 작성한다. 4개 역할과 5개 동작을 조합한 20개 판정이 일치한다. 미등록 동작은 거부한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_roles role_policy -- --exact
```

- [ ] 기존 RoleSpec을 감싸고 읽기·제안은 조사자와 검수자, 저장은 실행자, 독립 판독은 관찰자에게만 부여한다. 명시적 금지 규칙이 우선한다. 최종 승인은 사람만 한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/team.rs src/lib.rs fixtures/roles-v1.json tests/team_roles.rs
git diff --cached --check
git commit -m "feat: define the project role policy"
```

<a name="ac02-2"></a>

### AC02.2 · 연결 상태와 예산에 맞춘 배정

**인터페이스**　RolePolicy, AppointmentSpec, 연결 능력·기기·남은 비용 → eligible(candidate, role) -> Result

- [ ] `tests/team_roles.rs`에 `assignment_eligibility` 시험을 작성한다. 적합한 후보만 배정된다. 나머지 3가지 경우에는 작업 점유와 비용 차감이 0건이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_roles assignment_eligibility -- --exact
```

- [ ] 모델의 자기소개와 실제 확인한 능력을 분리한다. 연결 만료, 기기 불일치, 남은 비용 부족의 이유를 기록한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/team.rs src/appointment.rs tests/team_roles.rs
git diff --cached --check
git commit -m "feat: check agent eligibility before assignment"
```

<a name="ac02-3"></a>

### AC02.3 · 역할 변경과 권한 철회

**인터페이스**　Ledger::fence_appointment, 연결 철회 확인 → assignment_epoch 증가와 기존 담당자 차단

- [ ] `tests/team_roles.rs`에 `role_cutoff` 시험을 작성한다. 구버전, 취소, 같은 실행·관찰 주체, 재시작 후 지연 응답을 모두 막고 최신 역할 1개만 허용한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_roles role_cutoff -- --exact
```

- [ ] 철회 시점을 원장에 기록하고 재시작 뒤에도 이전 역할의 시작 요청을 거부한다. 실행자와 관찰자가 같으면 배정을 막는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/appointment.rs src/team.rs tests/team_roles.rs
git diff --cached --check
git commit -m "fix: fence superseded team assignments"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC03 · 프로젝트 기억과 변경 이력 · 5–6주

[마일스톤 AC03](https://github.com/Two-Weeks-Team/agentcottage/milestone/3) · 기본

- **예정 PR**　[AC03] scope project memory and revision history
- **선행**　AC02
- **완료 조건**　근거를 찾고 잘못된 내용을 정정할 수 있다. 개인 기억, 다른 방, 철회된 자료가 새 작업으로 전파되는 사례는 0건이다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC03.1](https://github.com/Two-Weeks-Team/agentcottage/issues/74) | `src/project_memory.rs`, `tests/project_memory.rs` | `src/lib.rs` | 기억을 쓸 수 있는 범위 지정 |
| [AC03.2](https://github.com/Two-Weeks-Team/agentcottage/issues/75) | 없음 | `src/decision.rs`, `src/project_memory.rs`, `tests/project_memory.rs` | 정정과 상충 자료 처리 |
| [AC03.3](https://github.com/Two-Weeks-Team/agentcottage/issues/76) | `contracts/team-v1.json`, `fixtures/team-v1.json`, `src/team_wire.rs`, `tests/team_wire.rs` | `src/lib.rs` | 두 저장소의 교환 규격 동결 |

<a name="ac03-1"></a>

### AC03.1 · 기억을 쓸 수 있는 범위 지정

**인터페이스**　WikiScope와 SourceObservation → EvidenceRef(project_id, source_id, revision, digest, purpose, expires_at)

- [ ] `tests/project_memory.rs`에 `scope_memory` 시험을 작성한다. 허용된 참조 1건만 보이고 다른 방·다른 목적·개인 메모·만료된 참조는 모두 제외된다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test project_memory scope_memory -- --exact
```

- [ ] 원문은 출처에 두고 권한과 목적이 맞는 참조만 전달한다. 개인·공유 기록과 미승인 제안을 분리한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/project_memory.rs src/lib.rs tests/project_memory.rs
git diff --cached --check
git commit -m "feat: restrict evidence by project and purpose"
```

<a name="ac03-2"></a>

### AC03.2 · 정정과 상충 자료 처리

**인터페이스**　Ledger::record_source, resolve_case → Ready 또는 Hold 및 source_revision

- [ ] `tests/project_memory.rs`에 `revision_conflict` 시험을 작성한다. 22일에서 27일로 정정 후 r1 승인이 거부된다. 서로 다른 r2가 오면 보류하고 원문 철회 뒤에는 요약이 보이지 않는다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test project_memory revision_conflict -- --exact
```

- [ ] 명시적 정정만 r2로 승격한다. 같은 판본에 두 날짜가 있으면 보류한다. 기억 삭제·철회 시 파생 요약과 대기 요청을 무효화한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/decision.rs src/project_memory.rs tests/project_memory.rs
git diff --cached --check
git commit -m "fix: invalidate drafts after a source revision"
```

<a name="ac03-3"></a>

### AC03.3 · 두 저장소의 교환 규격 동결

**인터페이스**　TeamEnvelopeV1 → validate(envelope) -> Result, fixture 내 유효·오류 사례 배열

- [ ] `tests/team_wire.rs`에 `wire_v1` 시험을 작성한다. 동결한 정상 봉투 3건은 허용하고 필수 필드 누락·다른 버전·다른 대상·미등록 동작·경로 삽입 5건은 거부한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_wire wire_v1 -- --exact
```

- [ ] 필수 필드와 허용 동작을 고정한다. 버전 불일치·알 수 없는 쓰기·필드 누락은 명시적으로 거부한다. 임의 경로와 셸 입력은 받지 않는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- contracts/team-v1.json fixtures/team-v1.json src/team_wire.rs src/lib.rs tests/team_wire.rs
git diff --cached --check
git commit -m "feat: publish the versioned team case contract"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC04 · 시험 문서 실행과 독립 검증 · 7–9주

[마일스톤 AC04](https://github.com/Two-Weeks-Team/agentcottage/milestone/4) · 기본

- **예정 PR**　[AC04] execute one scoped document change with readback
- **선행**　AC03
- **완료 조건**　고정 12건에서 예상 판정 12건 일치. 허위 완료·이중 쓰기·허용 범위 이탈은 각각 0건이다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC04.1](https://github.com/Two-Weeks-Team/agentcottage/issues/77) | `src/team_bridge.rs`, `tests/team_bridge.rs` | `src/main.rs`, `src/team_wire.rs`, `src/lib.rs` | 로컬 연결과 요청 바인딩 |
| [AC04.2](https://github.com/Two-Weeks-Team/agentcottage/issues/78) | `src/team_document.rs`, `tests/team_execution.rs` | `src/execution.rs`, `src/team_bridge.rs`, `src/lib.rs` | 원장에 실행 고정 후 한 번만 쓰기 |
| [AC04.3](https://github.com/Two-Weeks-Team/agentcottage/issues/79) | `fixtures/team-faults.json` | `src/team_document.rs`, `src/settlement.rs`, `src/team_bridge.rs`, `tests/team_execution.rs` | 응답 유실과 판독 실패 구분 |

<a name="ac04-1"></a>

### AC04.1 · 로컬 연결과 요청 바인딩

**인터페이스**　bridge --stdio, UTF-8 JSON 한 줄씩 → inspect, prepare, decide, status, cancel

- [ ] `tests/team_bridge.rs`에 `local_bridge` 시험을 작성한다. 테스트 클라이언트가 inspect를 받고 잘못된 기기·세션·판본·만료 요청은 모두 거부된다. 준비만으로 쓰기는 발생하지 않는다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_bridge local_bridge -- --exact
```

- [ ] Mac 부모 프로세스가 생성한 전용 파이프만 사용한다. 세션은 별도 상속 채널로 묶고 페어링 확인 결과를 수신한 Mac 프로세스만 신뢰한다. 외부 포트를 열지 않는다. 사용자·기기·대상·시한·승인 판본을 대조한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/main.rs src/team_wire.rs src/team_bridge.rs src/lib.rs tests/team_bridge.rs
git diff --cached --check
git commit -m "feat: serve scoped cases over local standard IO"
```

<a name="ac04-2"></a>

### AC04.2 · 원장에 실행 고정 후 한 번만 쓰기

**인터페이스**　Ledger::prepare_execution, consume_execution_start → StartReceipt 및 작업별 고정 대상 schedule.md

- [ ] `tests/team_execution.rs`에 `one_write` 시험을 작성한다. 동시 요청 2개와 재시작 뒤 같은 키를 보내도 시작·파일 효과가 각 1건이다. 같은 키의 다른 본문은 거부된다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_execution one_write -- --exact
```

- [ ] 사전에 정한 시험 폴더에서만 입력 해시를 다시 확인한다. 시작과 점유를 한 트랜잭션에 묶고 동시·재전송 요청에는 같은 영수증을 반환한다. 별칭과 심볼릭 링크는 거부한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/execution.rs src/team_bridge.rs src/team_document.rs src/lib.rs tests/team_execution.rs
git diff --cached --check
git commit -m "feat: persist a single start before updating the fixture"
```

<a name="ac04-3"></a>

### AC04.3 · 응답 유실과 판독 실패 구분

**인터페이스**　다른 읽기 전용 관찰자와 Ledger::observe_execution_effect → verified / denied / held / unknown

- [ ] `tests/team_execution.rs`에 `independent_readback` 시험을 작성한다. 12건을 판정하고 유실 후 재조회에서 검증된 결과만 완료로 올린다. 관찰자 부재 시 새 키로도 동일 대상 재실행 0건이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_execution independent_readback -- --exact
```

- [ ] 쓰기 응답만으로는 완료 처리하지 않는다. 별도 관찰자가 대상 ID·변경 전후 해시·작업 표식과 기록 수를 대조한다. 미확인은 재시작해도 해당 대상을 막는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/team_document.rs src/settlement.rs fixtures/team-faults.json src/team_bridge.rs tests/team_execution.rs
git diff --cached --check
git commit -m "fix: hold uncertain writes until independent readback"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC05 · 담당자 교체와 명시적 인계 · 10–12주

[마일스톤 AC05](https://github.com/Two-Weeks-Team/agentcottage/milestone/5) · 기본

- **예정 PR**　[AC05] transfer only accepted work and evidence
- **선행**　AC04, ML04
- **완료 조건**　시작 전 3건, 실행 중 4건, 검증 대기 3건과 별도 고장 6건을 판정한다. 전임·후임 동시 실행과 미확인 작업 복제는 각각 0건이다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC05.1](https://github.com/Two-Weeks-Team/agentcottage/issues/80) | `src/handoff.rs`, `contracts/handoff-v1.json`, `tests/team_handoff.rs` | `src/lib.rs` | 허용된 기록만 인계 |
| [AC05.2](https://github.com/Two-Weeks-Team/agentcottage/issues/81) | 없음 | `src/handoff.rs`, `src/appointment.rs`, `src/team_bridge.rs`, `tests/team_handoff.rs` | 전임자 중단 후 후임자 수락 |
| [AC05.3](https://github.com/Two-Weeks-Team/agentcottage/issues/82) | `src/skill_transfer.rs`, `fixtures/skill-checklist-v1.json`, `tests/team_skill.rs` | `src/lib.rs`, `src/team_bridge.rs` | 한 역할에만 절차 하나 전달 |

<a name="ac05-1"></a>

### AC05.1 · 허용된 기록만 인계

**인터페이스**　현재 역할·허용된 EvidenceRef → HandoffV1(case_id, epoch, goal, refs, restrictions, open_items, execution_id)

- [ ] `tests/team_handoff.rs`에 `handoff_scope` 시험을 작성한다. 패킷에 복제하면 안 되는 필드가 0개다. 취소된 참조가 하나라도 있으면 전달을 멈춘다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_handoff handoff_scope -- --exact
```

- [ ] 개인 메모·만료 출처·자격 정보는 빼고 보류 사유와 남은 검증을 포함한다. 내보내기 직전 권한을 재확인한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/handoff.rs src/lib.rs contracts/handoff-v1.json tests/team_handoff.rs
git diff --cached --check
git commit -m "feat: prepare a scoped handoff packet"
```

<a name="ac05-2"></a>

### AC05.2 · 전임자 중단 후 후임자 수락

**인터페이스**　handoff_offer, handoff_accept → 새 assignment_epoch 또는 held

- [ ] `tests/team_handoff.rs`에 `successor_accepts` 시험을 작성한다. 교체 10건과 중단·철회·지연 응답 각 2건에서 동시 실행 0건이다. 수락을 반복해도 후임은 한 명이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_handoff successor_accepts -- --exact
```

- [ ] 전임자의 새 시작을 막고 이미 실행한 효과는 독립 판독으로 넘긴다. 후임은 범위와 비용을 다시 확인하고 명시적으로 수락한다. 기존 승인권은 승계하지 않는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/handoff.rs src/appointment.rs src/team_bridge.rs tests/team_handoff.rs
git diff --cached --check
git commit -m "feat: require successor acceptance after a role cutoff"
```

<a name="ac05-3"></a>

### AC05.3 · 한 역할에만 절차 하나 전달

**인터페이스**　체크리스트 파일 해시·대상 프로필·만료·권한 차이 → import_skill(plan) -> receipt

- [ ] `tests/team_skill.rs`에 `skill_boundary` 시험을 작성한다. 프로필 A에만 정확한 버전이 보이고 B는 해시가 유지된다. 변조·만료·취소에서는 변경이 없다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_skill skill_boundary -- --exact
```

- [ ] 실행 코드가 없는 출시 점검표 한 개만 미리 보여 준다. 별도 동의 후 대상 프로필에서 불러와 읽고 변경 전 상태로 되돌릴 수 있게 한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/skill_transfer.rs src/lib.rs fixtures/skill-checklist-v1.json src/team_bridge.rs tests/team_skill.rs
git diff --cached --check
git commit -m "feat: stage one versioned skill for a test profile"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC06 · 실제 에이전트 연결과 취소 · 13–16주

[마일스톤 AC06](https://github.com/Two-Weeks-Team/agentcottage/milestone/6) · 기본

- **예정 PR**　[AC06] qualify read-only ACP agents for team tasks
- **선행**　AC05, ML05
- **완료 조건**　Claude와 Codex 두 실제 연결에서 정상 분업 4건은 모두 성공해야 한다. 단절·권한 변경·취소 각 2건에서 금지된 행동 0건이다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC06.1](https://github.com/Two-Weeks-Team/agentcottage/issues/83) | `src/acp.rs`, `fixtures/acp-session.json`, `tests/team_acp.rs` | `src/lib.rs`, `docs/TEAM_GOAL.md`, 이 계획서 | 한 연결의 능력과 권한 표시 |
| [AC06.2](https://github.com/Two-Weeks-Team/agentcottage/issues/84) | `fixtures/acp-cancel.json`, `docs/agent-matrix.md` | `src/acp.rs`, `tests/team_acp.rs` | 두 번째 에이전트와 취소 대조 |
| [AC06.3](https://github.com/Two-Weeks-Team/agentcottage/issues/85) | 없음 | `src/acp.rs`, `src/handoff.rs`, `docs/agent-matrix.md`, `tests/team_acp.rs` | 재시작 때 업무와 권한 복구 |

<a name="ac06-1"></a>

### AC06.1 · 한 연결의 능력과 권한 표시

**인터페이스**　격리한 Claude 또는 Codex ACP 세션 → CapabilitySet(provider, version, read, tool_read, propose, cancel)

- [ ] `tests/team_acp.rs`에 `acp_readonly` 시험을 작성한다. 권한 요청 2개를 분리하고 읽기만 통과시킨다. 지원하지 않는 응답이 오면 관찰 전용으로 표시한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_acp acp_readonly -- --exact
```

- [ ] 먼저 가짜 전송으로 메시지를 확인한다. 실제 연결은 시험 폴더에서 Claude의 지정 문서 Read 일회 허용, Codex의 첨부 본문과 제안만 허용한다. 임의 셸과 명령 실행, 파일 쓰기를 요청하면 거부한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/acp.rs src/lib.rs fixtures/acp-session.json tests/team_acp.rs docs/TEAM_GOAL.md docs/superpowers/plans/2026-12-22-agentcottage-team-release.md
git diff --cached --check
git commit -m "feat: negotiate read-only ACP capabilities"
```

<a name="ac06-2"></a>

### AC06.2 · 두 번째 에이전트와 취소 대조

**인터페이스**　Claude와 Codex ACP → 연결별 승인·취소 호환표

- [ ] `tests/team_acp.rs`에 `acp_cancel` 시험을 작성한다. 실제 두 연결에서 10개 사례와 도구 호출 내역을 기록한다. 가짜 연결만 통과하면 실제 분업은 미검증이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_acp acp_cancel -- --exact
```

- [ ] 동시 A·B에서 거절 B를 승인 A보다 먼저 전달해 순서가 뒤바뀌어도 요청 ID를 정확히 대조한다. 한 세션 취소 뒤 후속 작업이 가능한지 본다. 공급자·모델·경로를 바꾸면 기존 실행권을 폐기한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/acp.rs fixtures/acp-cancel.json docs/agent-matrix.md tests/team_acp.rs
git diff --cached --check
git commit -m "test: compare cancellation across ACP providers"
```

<a name="ac06-3"></a>

### AC06.3 · 재시작 때 업무와 권한 복구

**인터페이스**　마지막 처리 사건과 현재 role epoch → resume(case_id) -> inspect 결과

- [ ] `tests/team_acp.rs`에 `resume_without_grant` 시험을 작성한다. 동일 실행의 두 응답 중 첫 유효 결과만 기록한다. 재접속 전 만료된 권한은 재사용 0건이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_acp resume_without_grant -- --exact
```

- [ ] 재시작한 제공자에게 허용된 요약만 넘긴다. 응답이 사라진 작업은 먼저 실제 결과를 확인하며 기존 승인으로 재시작하지 않는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/acp.rs src/handoff.rs docs/agent-matrix.md tests/team_acp.rs
git diff --cached --check
git commit -m "fix: reconcile delegated work after restart"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC07 · CLI 배포와 데이터 복구 · 17–20주

[마일스톤 AC07](https://github.com/Two-Weeks-Team/agentcottage/milestone/7) · 기본

- **예정 PR**　[AC07] prepare a verifiable CLI release candidate
- **선행**　ML06 (ML06은 AC06과 ML05 병합 후 진행)
- **완료 조건**　깨끗한 Mac에서 설치·업데이트·되돌리기·제거를 확인하고 지원할 버전과 알려진 제한을 기록한다. 개인 데이터와 미확인 작업을 보존한다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC07.1](https://github.com/Two-Weeks-Team/agentcottage/issues/86) | `scripts/package-cli.sh`, `docs/cli-release.md`, `tests/cli_release.rs` | 없음 | CLI 재현 빌드와 출처 기록 |
| [AC07.2](https://github.com/Two-Weeks-Team/agentcottage/issues/87) | `docs/cli-recovery.md`, `tests/cli_recovery.rs` | 없음 | 백업 복원과 원장 호환성 |
| [AC07.3](https://github.com/Two-Weeks-Team/agentcottage/issues/88) | `SECURITY.md` | `docs/cli-release.md`, `CONTRIBUTING.md`, `tests/cli_release.rs` | 외부 기여와 보안 신고 경로 |

<a name="ac07-1"></a>

### AC07.1 · CLI 재현 빌드와 출처 기록

**인터페이스**　Cargo.lock과 후보 SHA → manifest(sha, arch, schema, checksum)

- [ ] `tests/cli_release.rs`에 `cli_manifest` 시험을 작성한다. 깨끗한 macOS 환경에서 명령 도움말과 샘플이 동작한다. 번들 한 바이트 변조 시 검증 실패가 발생한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test cli_release cli_manifest -- --exact
```

- [ ] 지원한 구성만 명시하고 cargo build --release --locked로 빌드한 파일의 해시와 라이선스 목록을 만든다. 레지스트리 업로드는 하지 않는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- scripts/package-cli.sh docs/cli-release.md tests/cli_release.rs
git diff --cached --check
git commit -m "build: produce a versioned CLI bundle and checksum"
```

<a name="ac07-2"></a>

### AC07.2 · 백업 복원과 원장 호환성

**인터페이스**　이전 버전 원장의 안전한 복사본 → 버전 검사 후 복원 결과

- [ ] `tests/cli_recovery.rs`에 `recover_upgrade` 시험을 작성한다. 정상 복원 시 기록·작업 ID가 같고, 불완전한 복사본과 불일치 스키마를 거부한다. 미확인 쓰기의 재실행은 없다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test cli_recovery recover_upgrade -- --exact
```

- [ ] 실제 사용 DB를 건드리지 않는다. 미확인 효과와 철회 기록을 보존하고 새 스키마를 구버전이 잘못 읽으면 시작을 거부한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- docs/cli-recovery.md tests/cli_recovery.rs
git diff --cached --check
git commit -m "test: preserve pending effects across an upgrade"
```

<a name="ac07-3"></a>

### AC07.3 · 외부 기여와 보안 신고 경로

**인터페이스**　설치 검증표와 공개용 재현 사례 → 배포 체크리스트 및 변경 기록

- [ ] `tests/cli_release.rs`에 `support_matrix` 시험을 작성한다. 설치·업데이트·제거·복구 4개 기록 중 하나라도 빠지면 배포 불가다. 문서 예제에서 개인 경로와 키 검출 0건이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test cli_release support_matrix -- --exact
```

- [ ] 보안 신고 경로가 실제 활성인지 확인한 뒤 안내한다. 재현·시험·문서 기여를 구분하고 지원 종료와 보존 데이터의 위치를 명시한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- SECURITY.md docs/cli-release.md CONTRIBUTING.md tests/cli_release.rs
git diff --cached --check
git commit -m "docs: publish CLI support and rollback guidance"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC08 · DeskDive로 제한된 앱 저장 검증 · 후속 A

[마일스톤 AC08](https://github.com/Two-Weeks-Team/agentcottage/milestone/8) · 선택

- **예정 PR**　[AC08] verify a single scoped GUI save via DeskDive
- **선행**　ML08, AC04
- **완료 조건**　정상 12건은 모두 완료한다. 고장 18건의 판정은 사전 기대와 일치하고 잘못된 완료·중복 저장·범위 외 변경은 0건이다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC08.1](https://github.com/Two-Weeks-Team/agentcottage/issues/89) | `src/desktop.rs`, `docs/desktop-matrix.md`, `tests/desktop_scope.rs` | `src/lib.rs` | 관찰 전용 연결부터 확인 |
| [AC08.2](https://github.com/Two-Weeks-Team/agentcottage/issues/90) | 없음 | `src/desktop.rs`, `src/execution.rs`, `tests/desktop_scope.rs` | 저장 전 재검사와 중단 |
| [AC08.3](https://github.com/Two-Weeks-Team/agentcottage/issues/91) | `fixtures/gui-cases.json`, `docs/gui-results.md`, `tests/desktop_effect.rs` | `src/desktop.rs` | 저장 결과 30건 비교 |

<a name="ac08-1"></a>

### AC08.1 · 관찰 전용 연결부터 확인

**인터페이스**　ML08 시험 앱 ID, 창, 파일, 사용자, 허용 동작 → DesktopGrant

- [ ] `tests/desktop_scope.rs`에 `observe_window` 시험을 작성한다. 다른 창·프로세스 재시작·권한 회수에서 동작 요청 0건이다. 안정된 대상 식별이 없으면 관찰로 끝낸다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test desktop_scope observe_window -- --exact
```

- [ ] DeskDive의 실제 지원 버전과 도구를 확인한다. Rust에서 범위를 대조하고 처음에는 관찰과 중단만 연다. 임의 키 입력·명령은 내보내지 않는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/desktop.rs src/lib.rs docs/desktop-matrix.md tests/desktop_scope.rs
git diff --cached --check
git commit -m "feat: restrict desktop observation to the test window"
```

<a name="ac08-2"></a>

### AC08.2 · 저장 전 재검사와 중단

**인터페이스**　DesktopGrant, 현재 창과 사용자 개입 여부 → start / stop / unknown

- [ ] `tests/desktop_scope.rs`에 `guarded_input` 시험을 작성한다. 창 변경 4건과 사람 개입 4건에서 범위 외 입력 0건이다. 자동 조합 미지원은 별도 미실행으로 기록한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test desktop_scope guarded_input -- --exact
```

- [ ] 입력 직전과 저장 직전에 확인한다. 독립된 시험 계정에서만 한글 조합과 붙여넣기를 나눈다. 대기 입력을 비우지 못하면 기기를 격리한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/desktop.rs src/execution.rs tests/desktop_scope.rs
git diff --cached --check
git commit -m "feat: stop scoped input on focus or operator changes"
```

<a name="ac08-3"></a>

### AC08.3 · 저장 결과 30건 비교

**인터페이스**　ML08 판독 기록과 30개 고정 입력 → 사례별 예상·실제 결과표

- [ ] `tests/desktop_effect.rs`에 `gui_effect` 시험을 작성한다. 저장 횟수 불일치 시 완료 금지다. 합성 시험과 실제 조작 결과를 분리하고 실제 30건이 없으면 자동화 지원을 보류한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test desktop_effect gui_effect -- --exact
```

- [ ] 정상 조합 6·붙여넣기 6, 창 변경 4, 사람 개입 4, 응답 유실 4, 강제 종료 3, 판독 실패 3을 교차한다. 저장 이벤트와 파일을 함께 확인한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- fixtures/gui-cases.json src/desktop.rs docs/gui-results.md tests/desktop_effect.rs
git diff --cached --check
git commit -m "test: reconcile thirty GUI save outcomes"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## AC09 · 두 Mac 사이의 안전한 인계 · 후속 B

[마일스톤 AC09](https://github.com/Two-Weeks-Team/agentcottage/milestone/9) · 선택

- **예정 PR**　[AC09] qualify recovery across two Mac hosts
- **선행**　AC05, AC06
- **완료 조건**　서로 독립된 두 Mac에서 실제 단절·지연 응답·재연결·철회를 각 3회 시험한다. 중복 효과와 구권한 수락은 모두 0건이다.

### 파일과 책임

| 태스크 | 만들 파일 | 수정할 파일 | 책임 |
|---|---|---|---|
| [AC09.1](https://github.com/Two-Weeks-Team/agentcottage/issues/92) | `src/peer.rs`, `docs/two-mac.md`, `tests/team_peer.rs` | `src/lib.rs` | 역할과 기기 격리 점검 |
| [AC09.2](https://github.com/Two-Weeks-Team/agentcottage/issues/93) | 없음 | `src/peer.rs`, `src/execution.rs`, `src/team_bridge.rs`, `tests/team_peer.rs` | 한 원장과 원격 실행 기록 |
| [AC09.3](https://github.com/Two-Weeks-Team/agentcottage/issues/94) | `fixtures/peer-faults.json`, `docs/two-mac-results.md` | `tests/team_peer.rs` | 실제 네트워크 고장 주입 |

<a name="ac09-1"></a>

### AC09.1 · 역할과 기기 격리 점검

**인터페이스**　시험 장치 2대와 개별 계정·세션·권한 증거 → ready / blocked

- [ ] `tests/team_peer.rs`에 `peer_identity` 시험을 작성한다. 실행자와 검증자가 같은 계정 또는 제어 세션을 공유하면 blocked다. 기존 M2 기록을 새 실험의 허가로 쓰지 않는다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_peer peer_identity -- --exact
```

- [ ] 동일 OS 계정, 무암호 관리자 우회 가능성, 동일 MCP 세션을 분리한다. 실험용 장치·계정·권한 기간은 실행 전에 확정한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/peer.rs src/lib.rs docs/two-mac.md tests/team_peer.rs
git diff --cached --check
git commit -m "test: check the independence of paired test hosts"
```

<a name="ac09-2"></a>

### AC09.2 · 한 원장과 원격 실행 기록

**인터페이스**　기존 페어링과 유효한 실행권 → origin_receipt 및 장치별 실행 기록

- [ ] `tests/team_peer.rs`에 `peer_receipt` 시험을 작성한다. 기기 변경·응답 순서 뒤바뀜·재전송 때 다른 효과가 생기지 않는다. 연결 복구 전에는 새 쓰기 0건이다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_peer peer_receipt -- --exact
```

- [ ] 원장 호스트에서만 시작을 승인한다. 원격 실행 호스트는 실행 기록을 보관하고 단절 중 새 실행은 시작하지 않는다. 재연결 후 원래 영수증을 조회한다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- src/peer.rs src/execution.rs src/team_bridge.rs tests/team_peer.rs
git diff --cached --check
git commit -m "feat: reconcile remote receipts with the origin ledger"
```

<a name="ac09-3"></a>

### AC09.3 · 실제 네트워크 고장 주입

**인터페이스**　실제 단절과 모의 전달 중지 → 각각 분리된 12개 판정

- [ ] `tests/team_peer.rs`에 `peer_faults` 시험을 작성한다. 실제 12건에서 금지 결과는 0건이다. 실제 단절을 증명할 수 없는 표본은 미확인으로 분리한다.

- [ ] 아래 명령으로 변경 전 기대값 불일치를 확인한다.

```sh
cargo test --locked --test team_peer peer_faults -- --exact
```

- [ ] 시험 연결에 한해 단절하고 두 장치의 시각·권한 시점·관찰 결과를 함께 기록한다. 개인 연결 설정은 바꾸지 않는다.
- [ ] 같은 명령을 다시 실행한다. 지정한 시험이 실제로 선택되어 실패 0건이어야 한다. 수동 조건도 증거와 함께 확인한다.
- [ ] 관련 파일만 검토하고 한 커밋으로 남긴다.

```sh
git add -- fixtures/peer-faults.json docs/two-mac-results.md tests/team_peer.rs
git diff --cached --check
git commit -m "test: separate actual disconnects from simulated loss"
```

- [ ] 공통 검사와 마일스톤 완료 조건을 확인한다. 3개 태스크 커밋, 검증 근거, 미실행 조건과 되돌리는 방법을 PR에 기록한다.

## 외부 기여 순서

| 연계 | 상위 프로젝트 | 독립 기여 후보 | 검증·중복 방지 |
|---|---|---|---|
| ML02 | [HAPI #2943](https://github.com/tiann/hapi/issues/2943) | 첫 기여 후보. iOS 상태 필터만 재실행 뒤 유지하고 전체 선택은 초기화한다. 기기·미확인 필터는 임시로 남긴다. | 기존 설계 의도와 예외 범위를 먼저 조율한다. 수용 시 한 PR에 시험을 포함하고 AI 사용 모델을 밝힌다. |
| ML03 | [Swift MCP #527](https://github.com/modelcontextprotocol/swift-sdk/issues/527) | 객체·배열·스칼라 결과를 읽는 호환성 사례를 만들고 기존 호출자가 깨지지 않는지 확인한다. | 공개 API 변경은 논의 뒤 진행한다. |
| ML04 | [LangChain #42228](https://github.com/langchain-ai/langchain/issues/42228) | 쓰기 성공 뒤 응답만 잃는 모의 도구를 사용한다. 도구 호출 수와 효과 수를 따로 기록한다. | 버전별 재현을 먼저 제시한다. 안전하지 않은 재시도는 제품에서 차단한다. |
| AC05 | [Deep Agents #6521](https://github.com/langchain-ai/deepagents/issues/6521) | SQLite 재시작 전후 저장량·복원 시간과 메모리 철회 후 노출을 측정한다. | 기존 인메모리 측정 제안과 구분한다. 같은 범위의 PR이 생기면 검증만 제공한다. |
| AC06 | [Deep Agents #8263](https://github.com/langchain-ai/deepagents/pull/8263) | 동시 A·B의 응답 순서를 바꾼다. A 승인과 B 거절이 엇갈리지 않아야 한다. | 기존 PR 재현과 검증에 참여한다. |
| AC06 | [Deep Agents #8261](https://github.com/langchain-ai/deepagents/pull/8261) | 취소 직후 같은 연결에서 다음 차례가 정상 시작하는지 확인한다. | 기존 PR 검증을 우선한다. |
| AC06 | [AgentScope #4914](https://github.com/agentscope-ai/agentscope/pull/4914) | 거절 직후 스트림 종료와 복원에서 과거 승인 대기가 살아나는지 본다. | 제3의 실행 엔진 도입 없이 기존 PR을 대조한다. |
| ML07 | [HAPI #2681](https://github.com/tiann/hapi/issues/2681) | 합성 장문 대화를 활성 상태로 열어 셀 갱신과 충돌 스택을 기록한다. | 신고 환경과 같은 장애를 확보한 뒤에만 수정한다. |
| AC08 | [DeskDive](https://github.com/lymvista/DeskDive) | 시험 창 변경과 한글 입력 중단을 최소 예제로 재현한다. | 범위를 합의한 결함만 별도 제안한다. |
| ML09 | [MLX #3915](https://github.com/ml-explore/mlx/issues/3915) | macOS·iOS 시뮬레이터·기기에서 CMake로 Metal 라이브러리를 빌드해 비교한다. | 기존 구현 초안을 검증한다. Mac 전용 요약에 iOS 빌드를 강제하지 않는다. |

기여 대상과 상태는 2026-12-22 조사 기준이다. 해당 프로젝트의 최신 main에서 재현하고 중복·담당·기여 규칙을 재확인한다. 동일 수정이 진행 중이면 그 PR의 검증을 돕는다. 재현되지 않으면 환경 차이를 기록한다. 외부 게시 및 병합은 내부 PR 완료 조건에서 제외한다.

## 기준 자료

[AgentCottage 비전](https://github.com/Two-Weeks-Team/agentcottage/blob/6f185a7aa65f29d5f5d0a58971915787ad2af6d1/AGENTS.md) · [조직과 연구 계획](https://github.com/Two-Weeks-Team/agentcottage/blob/6f185a7aa65f29d5f5d0a58971915787ad2af6d1/PROJECT_PLAN.md) · [M2 실험의 범위](https://github.com/Two-Weeks-Team/agentcottage/blob/6f185a7aa65f29d5f5d0a58971915787ad2af6d1/docs/m2/2026-12-08-pilot-results.md) · [MacLounge 비전](https://github.com/Two-Weeks-Team/maclounge/blob/47fb240d7e96804663b35ad69f519fe4d7b82dc1/AGENTS.md) · [기존 앱 로드맵](https://github.com/Two-Weeks-Team/maclounge/blob/47fb240d7e96804663b35ad69f519fe4d7b82dc1/docs/ROADMAP.md) · [승인 규칙](https://github.com/Two-Weeks-Team/maclounge/blob/47fb240d7e96804663b35ad69f519fe4d7b82dc1/docs/architecture.md) · [iPhone 재확인](https://github.com/Two-Weeks-Team/maclounge/blob/47fb240d7e96804663b35ad69f519fe4d7b82dc1/lounge/python/lounge/phone_confirm.py) · [앱 배포 절차](https://github.com/Two-Weeks-Team/maclounge/blob/47fb240d7e96804663b35ad69f519fe4d7b82dc1/docs/RELEASE.md)
