# Exact synthetic H3 cross-cohort verification

`/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`의 `docs/research/development/h3-cross-cohort`에서 동결 계획·오라클 `37db18536fda79325b8ed65444b61bdccdaf28de`, exact 소스·그림 `6b78ccd139049562f7a5a02ed581f430ca9aaabb`을 내부 독립 검토하세요. 과거 공개 allocation fixture/locked binary만 사용하세요. 봉인 자료, 실제 참여자 및 승인, Claude 초안, 원격 장비, 기존 PR을 그대로 두세요.

새 clean archive에서 잠긴 H3 바이너리 `c438bb831d89e9554c568cd6062006c186504084e881088d3fd90717182b28d9`의 `verify-plan`으로 구조 6/12 블록, 18/36 에피소드 확인 및 `prepare.py`의 동결 데이터 재생, `timeout 12 python3 -B -m unittest -v test_audit` 및 `replay.py`, Matplotlib 3.10.8 그림을 재현하세요. 두 구조의 다른 가명에도 같은 합성 주체의 재사용을 알아내고, 내부 반복·누락·충돌 시 알려진 반복 보존, 다른 plan/namespace·미배정 행 보류 및 항상 전체 분모를 유지하는지 확인하세요. 인물 토큰·가명은 결과에 노출되지 않습니다. Red에서 별칭 대조만으로 7건을 놓친 기록과 과거 수치적 13이 실제 표본 수가 아닌 점도 확인하세요. 귀속 의미, 검증 허점, Critical/Important/Minor를 기록하세요.

first.json SHA-256 `c395bc611c2315542135c39537300b5ad1c6e74b8a4e7d609e3c635e781b1916`, PNG `d69aaf334f0500b9f3730ea75ba6a500f21b7de6b282185d21f0418e81a138f6`. 두 그림과 일곱 비적격/미해결 결과를 원자료에 맞춰 대조하고 exact head·명령·exit와 함께 회신하세요.
