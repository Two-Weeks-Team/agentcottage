# AgentCottage 시작하기와 개발 로드맵

[English overview](../README.md) · [전체 마일스톤](https://github.com/Two-Weeks-Team/agentcottage/milestones) · [상세 개발 계획](superpowers/plans/2026-12-22-agentcottage-team-release.md) · [MacLounge 개발 계획](https://github.com/Two-Weeks-Team/maclounge/blob/main/docs/superpowers/plans/2026-12-22-maclounge-team-release.md)

AgentCottage는 여러 AI 에이전트가 한 프로젝트를 이어서 맡을 때, 누가 어떤 자료를 보고 어디까지 일할 수 있는지 기록한다. 담당자가 바뀌면 다음 에이전트는 **이미 확인한 결과와 남은 일**을 구분할 수 있어야 한다.

## 지금 확인할 수 있는 것

현재 공개된 코드는 Rust와 SQLite로 만든 명령줄 프로토타입이다. Mac에서 Git, Rust와 Cargo, C 컴파일러를 준비하고 저장소 루트에서 실행한다. 처음 빌드할 때 의존성을 내려받을 수 있다. 예제에는 모델 계정이나 다른 기기가 필요 없다.

```sh
demo_dir="$(mktemp -d)" &&
cargo run --locked --quiet -- demo --state "$demo_dir/demo.sqlite3"
```

- 첫 작업의 결과를 확인할 수 없으면 같은 작업 공간으로 들어오는 두 번째 요청이 막힌다. 데이터베이스를 다시 열어도 이 상태가 유지된다.
- 각 프로필에 예제 메모 한 건씩을 따로 승인한다. 한 프로필의 승인으로 다른 프로필에 메모를 넣으려는 요청은 거절된다.
- 마지막 줄의 `effects=2`는 두 프로필에 각각 한 건씩 기록됐다는 뜻이다. 같은 요청을 다시 보내도 기록 수가 늘지 않는다. 다시 실행할 때는 새 임시 폴더를 만든다.

[실행 결과와 SQLite 조회](../README.md#try-the-demo) · [응답 유실과 인계 시험](../README.md#test-a-lost-reply)

### 두 Mac에서 확인한 범위

[2026년 12월 8일 실험](m2/2026-12-08-pilot-results.md)에서는 Mac mini가 격리된 작업 폴더의 README에 77바이트를 추가한 뒤 응답 전달을 일부러 보류했다. 수신 프로그램을 재시작해 원래 응답을 복구했고, 관찰자가 파일을 직접 읽어 한 번만 변경된 것을 확인한 뒤 후임자가 업무를 수락했다.

네 역할을 모두 AI가 맡은 단 한 번의 실험이다. 계정 격리에 한계가 있었고, 마지막 검사 스크립트는 선택 항목을 필수로 읽어 종료 코드 1을 반환했다. 기존 기록을 읽기 전용으로 다시 확인했다. 사람이 들인 시간, 실제 네트워크 단절, 일반 앱의 저장 동작은 이 결과로 판단할 수 없다.

## MacLounge와 함께 만들 흐름

납기가 22일에서 27일로 바뀌었다고 하자.

1. **“납기가 언제야?”** MacLounge가 날짜와 출처를 보여준다. AgentCottage는 담당자가 해당 자료를 볼 수 있는지 확인한다.
2. **“일정 초안을 고쳐 줘.”** 수정할 문서와 바뀔 내용을 제시한다. “좋네”라는 답만으로 저장하지 않는다.
3. **iPhone에서 최신 변경안을 승인한다.** Mac에서 승인 대상과 버전을 다시 확인해 시험 문서 한 개를 수정한다. 저장 후 응답이 끊기면 재실행을 멈추고 결과를 확인한다.
4. **담당자를 바꾼다.** 후임자가 허용된 업무와 근거를 수락한다. 각 에이전트의 개인 기억은 그대로 둔다.

이 연동은 개발 목표다. MacLounge는 Mac과 iPhone에서 질문과 승인, 철회를 받는다. AgentCottage는 역할, 권한, 실행 기록과 검증 결과를 관리한다. 두 앱은 각자 데이터베이스를 유지한다.

## 개발 순서

기본 7단계의 예상 기간은 20주다. 같은 행에서는 왼쪽 프로젝트의 PR을 먼저 병합한다. **프로젝트별 마일스톤 하나에 PR 하나, 이슈 하나에 검증을 포함한 커밋 하나**를 배정한다. 각 단계 링크에서 세부 이슈 세 개를 열 수 있다.

| 예상 기간 | 먼저 진행 | 이어서 진행 | 사용자가 확인할 결과 |
| --- | --- | --- | --- |
| 1–2주 | [AC01 · 공개 범위와 실행 절차](https://github.com/Two-Weeks-Team/agentcottage/milestone/1) | [ML01 · 개발 환경](https://github.com/Two-Weeks-Team/maclounge/milestone/6) | 처음 설치한 환경에서 같은 예제를 재현한다. |
| 3–4주 | [AC02 · 역할과 권한](https://github.com/Two-Weeks-Team/agentcottage/milestone/2) | [ML02 · 요청 의도](https://github.com/Two-Weeks-Team/maclounge/milestone/7) | 질문, 작업 요청, 승인을 구분하고 실행 권한을 확인한다. |
| 5–6주 | [AC03 · 프로젝트 기억](https://github.com/Two-Weeks-Team/agentcottage/milestone/3) | [ML03 · 변경 이력](https://github.com/Two-Weeks-Team/maclounge/milestone/8) | 변경된 날짜의 출처와 정정 내역을 확인한다. |
| 7–9주 | [AC04 · 문서 변경과 검증](https://github.com/Two-Weeks-Team/agentcottage/milestone/4) | [ML04 · iPhone 승인](https://github.com/Two-Weeks-Team/maclounge/milestone/9) | 폰에서 결정한 변경이 Mac에 반영됐는지 확인한다. |
| 10–12주 | [AC05 · 명시적 인계](https://github.com/Two-Weeks-Team/agentcottage/milestone/5) | [ML05 · 인수 화면](https://github.com/Two-Weeks-Team/maclounge/milestone/10) | 후임자가 수락한 업무와 허용된 근거만 이어받는다. |
| 13–16주 | [AC06 · 에이전트 연결](https://github.com/Two-Weeks-Team/agentcottage/milestone/6) | [ML06 · 선제 제안 평가](https://github.com/Two-Weeks-Team/maclounge/milestone/11) | 두 에이전트의 동작과 취소 결과를 비교한다. |
| 17–20주 | [AC07 · CLI 배포 후보](https://github.com/Two-Weeks-Team/agentcottage/milestone/7) | [ML07 · 앱 시험 배포](https://github.com/Two-Weeks-Team/maclounge/milestone/12) | 설치, 백업, 복구와 버전 호환성을 점검한다. |

**선택 실험**은 별도로 진행한다.

- [ML08 · 한글 시험 앱](https://github.com/Two-Weeks-Team/maclounge/milestone/13) → [AC08 · DeskDive 저장 검증](https://github.com/Two-Weeks-Team/agentcottage/milestone/8). 한글 입력과 저장 결과를 독립적으로 관찰할 수 있는 앱에서만 시험한다.
- [AC09 · 두 Mac의 장애 복구](https://github.com/Two-Weeks-Team/agentcottage/milestone/9) → [ML09 · MLX 기반 제안](https://github.com/Two-Weeks-Team/maclounge/milestone/14). 기기 간 인계와 로컬 모델의 제안 품질을 각각 평가한다.

## 첫 단계와 기존 자료

먼저 [공개 권리 검토 #68](https://github.com/Two-Weeks-Team/agentcottage/issues/68), [납기 예제 고정 #69](https://github.com/Two-Weeks-Team/agentcottage/issues/69), [기여자 검증 절차 #70](https://github.com/Two-Weeks-Team/agentcottage/issues/70)을 진행한다. 라이선스가 확정될 때까지 재배포와 코드 기여 모집은 보류한다. [문제 제보](https://github.com/Two-Weeks-Team/agentcottage/issues/new)에는 재현 명령과 예상 결과를 적고 개인 경로, 실제 문서, 키와 데이터베이스는 제외한다.

[초기 설계서](../PROJECT_PLAN.md)의 M0–M5는 초기 연구와 실험을 이해하기 위한 구분이다. 현재 개발 순서와 완료 기준은 [AC01–AC09 상세 계획](superpowers/plans/2026-12-22-agentcottage-team-release.md)을 따른다.
