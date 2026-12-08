# H1 crossed carrier patch review

AgentCottage H1 교차 채점 패치와 증거를 프로젝트 내부에서 독립적으로 읽기 전용 검토하세요. 소스는 `53b760f3e5d7f51d81c54115fe381cb285f4baa3`, 증거는 `26f81569b245c7b8a7c2a37998e0fb0058f59584`, 매니페스트 등록은 `fe17ccff9a229fc1a1307b4d9d68d021e770f211`입니다. 소스 워크트리는 `/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`이고 검토 대상은 `docs/research/development/h1-crossed-carrier-admission`과 연결된 그림 매니페스트입니다. 패치는 SHA-256 `3da90bc69c5e5d20fec7d3fed4d1cce3d829556f98dcc08f9d9f852816b85248`입니다. 새 워크트리나 에이전트 생성 없이 임시 아카이브를 사용하세요.

고정 아카이브에 패치를 적용해 잠금 오프라인 릴리스와 CLI를 확인하세요. 확인할 핵심은 별도 custody 서명, 교차 조건 키와 고정 루트 순서, 같은 브로커·오라클·도달 응답과 비용의 바인딩입니다. 지정 두 번째 응답은 비교 3건, 세 번째 응답으로 옮긴 두 사례는 0건인지 확인하세요. 91 유료 요청과 H2 48건, 미확인 1건 및 day 79 귀속, 네 무결성 거부와 원 명령·민감도 결과의 보존을 확인하세요. 가능하면 합성 입력만 사용해 기존 custody 서명을 재사용한 조건 바꿔치기나 역할 분리의 독립 대조를 한 건 수행하세요. 그림을 열어 원 수치와 대조하세요. 정확한 head, 명령·exit·해시, Critical/Important finding, 실증 산입 여부, 실제 비교에 남는 요구 사항을 보고하세요.

로컬 검토와 이미 공개된 합성 픽스처 범위만 사용하세요. 원본 봉인, 실제 역할과 권한, 원격 기기, 기존 PR, 공유 Claude 초안은 그대로 유지하세요. 이 검토는 최종 외부 검토나 실증 승인과 별개입니다.
