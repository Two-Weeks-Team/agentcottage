# Exact synthetic H1 registry timing evidence review

`/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`의 `docs/research/development/h1-registry-timing-evidence`에서 동결 문서·오라클 `942a54f7f9d9a92a4b4a0df0b1fcf4ad22712d94`와 exact 실행 소스 및 증거 `20d0af104344a7e80f426cd16dbbe61a47f03a8d`를 내부 독립 검토하세요. 공유 Claude 초안, 봉인 자료, 외부 역할, 원격 장비와 PR을 그대로 두세요.

정확한 archive에서 Python 3.12.4로 `timeout 10 python3 -B -m unittest -v test_timing`과 `timeout 10 python3 -B replay.py`를 재현하세요. 문자 그대로의 16건 및 가능한 시각 점으로 판정한 구간 전수 900건, 하나의 검증된 연락 비용 유지, 3 delivered/3 timeout/6 unresolved/4 inconsistent, claim 2와 explicit empty 1 분리, 다른 시계·시도 및 불완전 capture를 확인하세요. 첫 의미 있는 Red가 마감에 걸친 경우를 timeout으로 잘못 판정한 점, 추가 Red의 누락·혼동을 보존했는지, 관련 기술 범위의 추가 실패를 검토하세요. 실제 clock evidence나 운영 승인을 대체하지 않는 판단과 18/26 본래 범위를 확인하세요.

같은 호스트 Matplotlib 3.10.8로 `timeout 15 python3 -B render.py first.json /tmp/<scratch>/replay.png`를 재현하고 두 파일을 열어 다섯 구간과 합성 범위를 대조하세요. JSON SHA-256 `6f715846879f49b04e3bfca7e87c424ceb03e89105ce00a29721dabc1b312f79`, PNG `9256cf58958a5c30e01ddf5bc6277c7e11140ae6081dd772a7f34993d7bdbc41`. 정확한 head, 명령과 exit, 해시, Critical·Important·Minor를 남기세요.
