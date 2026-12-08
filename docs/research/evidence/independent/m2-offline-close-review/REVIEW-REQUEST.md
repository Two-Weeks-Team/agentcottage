# Exact synthetic M2 offline terminal close review

`/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`의 `docs/research/development/m2-offline-close`에서 동결된 `fe4f26ce3a52cd9b393f70b3d64a4a0695621de2`와 소스·그림 `aba805c4bacfe4f47ff754330efee06ee4b20cb3`를 읽기 전용 프로젝트 내부 독립 검토하세요. 기존 M2 초안의 exact offline request 종료 → route restore → 동일 journal unused 확인과 대비하고, 원격 장비·실제 역할·기존 Claude 초안·봉인 자료·PR을 그대로 두세요.

새 clean Git archive에서 `timeout 12 python3 -B -m unittest -v test_audit` 3개와 독립 100개 interval 관계, `replay.py` 16건, Matplotlib 3.10.8 PNG를 재현하세요. 3건의 합성 종료 충족, 12건 재조정, 기존 start 보존 및 중지 1건, 약한 timeout-only Red 실패 14개, exact request/route/recorder·시간·journal/epoch/target 바인딩과 가정 범위를 검토하세요. 현재 native/운영 승인/전송 검증을 대체하지 않습니다. first.json SHA-256 `e9e02d2ce69bed0c957192199172e901271b9d737a90ff9213802d906a5b9da2`, PNG `259b01da3835f0dc1bc450084dfa963225fd4ea0877d0b819ae307b17511c321`. 두 그림과 exact head, 명령·exit·해시·Critical/Important/Minor를 기록하세요.
