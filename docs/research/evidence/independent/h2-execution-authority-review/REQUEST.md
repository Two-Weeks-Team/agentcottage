# H2 execution authority exact-head review

AgentCottage 공개 합성 H2 실행 권한을 로컬에서 독립 검토하세요. 대상 작업 트리는 `/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`, 깨끗한 재생 대상은 `01045d23af3e0805256e3ed6723b750921698c63`, 산출물은 `a9e3addf3a007ffc1460a3a4986e9103b38efee0`입니다. `docs/research/development/h2-execution-authority`만 사용하세요. `verify.sh`에 명시한 두 Git 입력은 이미 공개된 합성 개발 자료입니다.

양쪽 청정 재생, 9개 테스트, red의 2개 테스트와 3개 실패 하위 사례를 확인하세요. 첫 JSON의 SHA-256은 `22d230c6b5c23eace07c544cda5102ac6716e384622f4196addf8e1d9f7ae49c`, PNG는 `ebbd6cffff4a0d074e6e7908b396d3b4c51e9d9d50d3f029059878feacfb2a8a`입니다. 두 epoch 순서에서 독립 권한 읽기와 실제 day 81 파일 쓰기의 순서, `SQLITE_BUSY`가 일어난 구간, 신·구 pin 재승인 대조, 실행 거부와 기존 파일의 동일 바이트, 현재 거부와 레거시 grant 구분을 점검하세요. 검증된 부재와 관찰 불가를 구분하세요. 렌더러에서 결과를 대조하고 명령, exit, 해시, Critical/Important와 출처·효과·권한의 한계를 보고하세요. 독립 프로세스 관찰과 인증된 독립 운영을 구분하세요. 이 증거는 협조적인 단일 호스트 합성 개발에 한정되고 실증에는 0건으로 산입합니다.

리뷰 전용입니다. Git 작업 트리, 기존 PR, 원격 장치, 승인, 봉인 원본, 공유 Claude 초안과 기존 워커를 그대로 두세요. 임시 로컬 경로에서 진행하세요.
