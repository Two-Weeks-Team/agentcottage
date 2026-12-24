# AgentCottage 공동 개발 목표

사람과 여러 에이전트가 프로젝트를 이어서 맡을 수 있게 한다. 역할과 접근 범위를 정하고, 허용된 근거만 기억하고, 승인한 변경을 실행한 뒤 다른 경로로 결과를 확인해 후임자에게 넘긴다.

[공동 비전](../AGENTS.md) · [이 저장소의 단계별 수용 기준](superpowers/plans/2026-12-22-agentcottage-team-release.md) · [MacLounge 연계 계획](https://github.com/Two-Weeks-Team/maclounge/blob/main/docs/superpowers/plans/2026-12-22-maclounge-team-release.md)

## 진행 순서

AC01–AC07은 기본 개발 단계다. AC08과 AC09는 각각 선행 조건과 실제 시험 환경을 확인해 진행하는 선택 실험이다. 기존 M0–M5 설계와 두 Mac의 파일 실험 기록은 구분해서 보존한다.

| 마일스톤 | 선행 병합 | 태스크 순서 |
| --- | --- | --- |
| [AC01 · 공개 기여 절차와 Rust 재현 시험](https://github.com/Two-Weeks-Team/agentcottage/milestone/1) | – | [#68](https://github.com/Two-Weeks-Team/agentcottage/issues/68) · [#69](https://github.com/Two-Weeks-Team/agentcottage/issues/69) · [#70](https://github.com/Two-Weeks-Team/agentcottage/issues/70) |
| [AC02 · 역할과 권한의 경계](https://github.com/Two-Weeks-Team/agentcottage/milestone/2) | AC01 | [#71](https://github.com/Two-Weeks-Team/agentcottage/issues/71) · [#72](https://github.com/Two-Weeks-Team/agentcottage/issues/72) · [#73](https://github.com/Two-Weeks-Team/agentcottage/issues/73) |
| [AC03 · 프로젝트 기억과 변경 이력](https://github.com/Two-Weeks-Team/agentcottage/milestone/3) | AC02 | [#74](https://github.com/Two-Weeks-Team/agentcottage/issues/74) · [#75](https://github.com/Two-Weeks-Team/agentcottage/issues/75) · [#76](https://github.com/Two-Weeks-Team/agentcottage/issues/76) |
| [AC04 · 시험 문서 실행과 독립 검증](https://github.com/Two-Weeks-Team/agentcottage/milestone/4) | AC03 | [#77](https://github.com/Two-Weeks-Team/agentcottage/issues/77) · [#78](https://github.com/Two-Weeks-Team/agentcottage/issues/78) · [#79](https://github.com/Two-Weeks-Team/agentcottage/issues/79) |
| [AC05 · 담당자 교체와 명시적 인계](https://github.com/Two-Weeks-Team/agentcottage/milestone/5) | AC04, ML04 | [#80](https://github.com/Two-Weeks-Team/agentcottage/issues/80) · [#81](https://github.com/Two-Weeks-Team/agentcottage/issues/81) · [#82](https://github.com/Two-Weeks-Team/agentcottage/issues/82) |
| [AC06 · 실제 에이전트 연결과 취소](https://github.com/Two-Weeks-Team/agentcottage/milestone/6) | AC05, ML05 | [#83](https://github.com/Two-Weeks-Team/agentcottage/issues/83) · [#84](https://github.com/Two-Weeks-Team/agentcottage/issues/84) · [#85](https://github.com/Two-Weeks-Team/agentcottage/issues/85) |
| [AC07 · CLI 배포와 데이터 복구](https://github.com/Two-Weeks-Team/agentcottage/milestone/7) | ML06 (ML06은 AC06과 ML05 병합 후 진행) | [#86](https://github.com/Two-Weeks-Team/agentcottage/issues/86) · [#87](https://github.com/Two-Weeks-Team/agentcottage/issues/87) · [#88](https://github.com/Two-Weeks-Team/agentcottage/issues/88) |
| [AC08 · DeskDive로 제한된 앱 저장 검증](https://github.com/Two-Weeks-Team/agentcottage/milestone/8) | ML08, AC04 | [#89](https://github.com/Two-Weeks-Team/agentcottage/issues/89) · [#90](https://github.com/Two-Weeks-Team/agentcottage/issues/90) · [#91](https://github.com/Two-Weeks-Team/agentcottage/issues/91) |
| [AC09 · 두 Mac 사이의 안전한 인계](https://github.com/Two-Weeks-Team/agentcottage/milestone/9) | AC05, AC06 | [#92](https://github.com/Two-Weeks-Team/agentcottage/issues/92) · [#93](https://github.com/Two-Weeks-Team/agentcottage/issues/93) · [#94](https://github.com/Two-Weeks-Team/agentcottage/issues/94) |

두 프로젝트는 공동 계획의 **전체 순서**와 각 단계의 **선행**을 함께 따른다. 기본 단계는 같은 번호의 AgentCottage PR이 먼저다. 후속 A는 ML08 → AC08, 후속 B는 AC09 → ML09 순서다. 선행 단계가 진행 중일 때는 환경 확인, 기존 시험 재현과 독립 준비를 진행한다. 선행 병합을 확인한 뒤 호환되는 버전에서 연동을 검증한다.

## 구현과 검증

AC05와 ML05까지는 실행 Codex가 구현하고 Claude가 독립 검토한다. AC06과 ML06부터는 각 프로젝트의 지정 Claude가 전용 워크트리에서 구현부터 시험, 커밋, PR 작성과 검토 의견 반영까지 맡는다. 구현에 참여하지 않은 관리 Codex가 독립 검토와 실증, 병합과 `main` 확인을 맡는다. 실행 Codex는 검증 자동화와 회귀 시험을 지원하며 구현 파일을 함께 편집하지 않는다.

단계마다 사용자가 실제로 할 수 있어야 하는 일과 수용 조건을 먼저 확인한다. 그 결과에 필요한 변경만 포함하고, 범위 안의 수정과 시험은 건별 승인 없이 묶어 진행한다.

1. 최신 `main`에서 첫 미완료 단계를 선택한다. 계획서의 단계별 완료 조건과 세 이슈의 예상 결과, 검증 명령을 기준으로 삼는다. 자동 시험과 실기기·사람 검증을 구분하고 필요한 환경과 실패·복구 판정을 실행 전에 기록한다.
2. 마일스톤당 PR 하나를 만든다. 이슈 하나당 시험과 구현을 포함한 커밋 하나를 순서대로 쌓는다. 검토 중 수정은 해당 커밋에 반영한다. 각 시험은 재시도를 포함해 두 시간 이내에 끝내고 실제 관찰 시간을 기록한다.
3. 실행 담당자는 두 저장소의 기준 SHA, PR의 head SHA, 환경, 명령, 종료 코드, 시험 수와 결과, 정제한 근거를 남긴다. 각 결과를 통과·실패·차단·미실행으로 구분한다. 모의 결과로 실기기나 사람의 검증을 대체하지 않는다.
4. 해당 head의 필수 검사 통과와 독립 검토자의 명시적 GO를 기록한다. AC05와 ML05까지는 Claude가, AC06과 ML06부터는 해당 프로젝트의 관리 Codex가 승인한다. 작성자는 자신의 변경을 승인할 수 없다. 지적을 해결하고 head가 바뀌면 새 head에서 검사와 독립 검토를 다시 받는다. 호스팅 환경에서 검사 실행 자체가 막히면 같은 head의 깨끗한 사본에서 필수 CI 전체를 통과하고 같은 독립 검토자의 명시적 GO를 기록한다. 실제 실패는 원인을 수정한 뒤 다시 검증한다.
5. 수용 기준이 충족되면 관리 담당자가 검토한 head를 지정해 merge commit으로 병합한다. 원격 `main`의 내용과 적용되는 검사를 확인하고 PR과 근거를 연결한 다음 세 이슈와 마일스톤을 닫는다. 상대 프로젝트에 확정된 버전과 변경점을 전달하고 다음 단계를 진행한다.

## 종료 조건

기본 단계의 구현·검증·병합을 확인하고 선택 실험의 수행 여부와 근거를 별도로 기록한다. 시작한 실험은 해당 수용 기준을 적용한다. 전제 조건이 빠진 실험은 열린 상태로 남긴다. 필요한 증거가 없으면 해당 작업을 완료 처리하지 않는다. 막힌 이유와 재개 조건을 남기고 독립적으로 가능한 작업을 계속한다.

권리 확인 전에는 라이선스를 임의로 채택하거나 재배포하지 않는다. 응답이 끊겼거나 저장 결과가 불확실하면 재실행을 보류하고 독립적인 관찰을 먼저 확보한다. 비용 발생, 외부 프로젝트 제출, 실사용 데이터 전송, 공개 배포는 개발 완료와 별개로 다룬다.
