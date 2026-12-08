# AgentCottage M2 two-Mac pilot results

The December 8, 2026 pilot recorded one authorized origin start, one independently confirmed README effect, and one accepted handoff. The origin ledger also recorded a receiver-side offline denial and an owner-signed stale-epoch denial. The final scripted audit exited 1. A read-only check verified the stale denial and single effect from existing receipts without replaying any stage.

## Scope and preflight

- The human owner approved the scope in advance. AI coding agents performed every role action during the run. Codex used the respective role keys to operate the owner and successor roles on a MacBook Pro and the executor role on a Mac mini. Claude operated the observer role under a separate OS account, key, and session on the Mac mini. The successor used a separate key and session under the same MacBook Pro account as the owner role. The evidence covers protocol mechanics with agent-operated roles. Human role behavior and effort were outside the measured scope.
- The execution binary came from main `b973d1a905d03b7bbac99625a7d07951e52a12aa`. The isolated receiver checkout had HEAD `463434d2d2e6d5c1058fb3f9a029d19e41e617c7`. Its authorized effect was a single 77-byte append to `README.md`. The signed lease covered 14:00–14:50 UTC. A separate operating rule required the run to stop before any new stage if settlement had yet to complete at 14:40 UTC.
- A three-sample preflight placed the Mac mini minus MacBook Pro offset in `[-0.450, +0.982]` seconds. Claude reported a difference below one second in the observer role's check immediately before live traffic. The unsigned automation rehearsal took 3.432 seconds against a 20-second gate.
- The enrollment and plan capped new cost at zero units. The execution path used the local binary, Git, SQLite, and the existing Orca pairing. That path made zero external paid-service or model API calls. The coding agents used models under existing subscriptions to operate the roles, and the pilot incurred zero new charges. The origin audit found a budget unit limit of zero.

## Execution record

All times are UTC on December 8, 2026. Times reflect the origin log unless an observer or receiver timestamp is specified. Exit 1 on an expected refusal carries a result envelope.

| Stage | Time | Exit and evidence |
| --- | --- | --- |
| Anchor validation and enrollment | Before 14:00 | OpenSSL independently verified all four signatures. Origin and receiver `verify-anchor`, `sign-enrollment`, and `origin-enroll` each exited 0. The enrollment receipt activated the zero-unit authority at 14:00. |
| Watcher, registration, and baseline | 14:00:04.708–14:00:16 | The observer watcher started at 14:00:04.708. Receiver registration and preparation checks passed, the observer signed the baseline, and `origin-prepare` exited 0. |
| ① Pre-issuance offline denial | 14:00:16–14:00:18 | The observer signed the before-image while origin start forwarding for the trial request was disabled. `receiver-refuse-offline` and `origin-record-offline` both returned the expected exit 1. Both recorded the same refusal bytes and the origin had issued zero starts for that request. |
| ② Normal apply | 14:00:18–14:00:24 | The executor's request and the observer's route proofs yielded one origin start. The live signed transfer and apply took 5.150 seconds, within the 30-second request window. Issuance and application succeeded. |
| ③ Withheld ACK | 14:00:24 | The receiver saved the original ACK and withheld the envelope from the origin. The origin had one start and zero effect receipts at this point. |
| ④ Receiver restart and recovery | 14:00:26 | A new receiver CLI process reopened the same journal. `receiver-recover` exited 0 and returned the original ACK byte for byte. The README inode stayed the same across recovery. |
| ⑤ Independent readback and settlement | 14:00:26 | The observer account read the actual README and signed the expected after digest. `origin-settle` exited 0 with `Confirmed`; the ledger then had one start and one effect receipt. |
| ⑥ Handoff and successor follow-through | 14:00:26–14:00:29 | Offer, acceptance, recording, and recovery exited 0. The original offer and acceptance bytes survived reopening. The successor read the recorded scoped grant and the settled readback in its own session, with zero remaining units. |
| ⑦ Stale request after cutoff | 14:00:31 | A fresh request ID at epoch 0 received the expected signed exit 1 after cutoff to epoch 1. `origin-verify-revocation` exited 0. The read-only audit found no start for that request. |
| Final checks | 14:00:31–14:00:50 | The wrapper exited 1 after verification because it indexed the optional `issued_start_digest` field, which the valid unissued result omits. Read-only inspection confirmed one start and one effect. A separate receiver check found the expected README digest, the exact suffix, the original Git HEAD, and only README modified. The observer watcher completed with exit 0. |

## Evidence digests

All values below are SHA-256. The evidence custodians retain the original files and journals privately.

| Input or receipt | SHA-256 |
| --- | --- |
| macOS arm64 release executable | `e373f15d7182d921152f33424f6435a3e37392c0a51153e7149a504d220e4482` |
| Signed anchor bundle | `3f375bc64015b965e445cb30afe9517ed5032ce0aa05268bae2963f7556f189e` |
| Anchor payload | `772bab05d9cd72a2dd156acfcdd8baeb7a7e6b67d98296cdad8df932f7a0c92f` |
| Four-role public-key pin | `e5e2c77f8a7212a23bdefd85519e04227385c8b51233e0201199d9872a727ee4` |
| Connection record | `10161e2790bc857aa1369b761bbdd587e5fc8b3130927641898e9e979dbfa3a8` |
| Signed enrollment | `98c0b3ff617d746ad2744495484a30725d4f0df8189fab1e3058389b16ab3805` |
| Enrollment receipt | `a993ad8f1a713d5c3902e8ac44a6d64f8396674c5a8f74042cc858eb0f5e7172` |
| Receiver registration and preparation | `5a09f2cc35b12deeff4202d4bfd137fdbd4a6fc7a85d5368f1ba616e153f1238` |
| Observer baseline | `80ab1c4a98e3978d6d69cea664d0bec67ae4d317dda7a5163e70c0ae75693749` |
| Offline request | `bb0fab9411172ed9053cf6a88b18f5b8bb919fbdcd92d0e20dc87558fc517220` |
| Offline observation | `bc53216aeccfa296de4e32e4727ccc261ed72a7b3017b791e451ebce442eade1` |
| Offline refusal at receiver and origin | `20ae5beef3524181d91f8ee25a07c1c57389473078c99c033e555f6c0b33282a` |
| Normal start request | `313529c2f865c4506591a3eff1dedbbc7f4dc64c5078214fe2d1052dac397b7e` |
| Request route proof | `11d2e2f74e3a6ace1c4921189be39087ba9cc048cbb39afbaeb6b3ec66136b11` |
| Origin start receipt | `bd5b5def18ca1aeb445a8c8d97cea60f66cd0ee59c1c48f019c50434bcdff525` |
| Apply route proof | `2a96208d9e1f2878b609a474fae379383b3c14731da1d5a68e2c2f1d5b4e8c4d` |
| Withheld receiver ACK and recovered terminal receipt | `cc1200d7f03cd2718a0045d0f2987a03be5a6022b5e33a5df3064a671f4e8b88` |
| Independent observer readback | `ed7ddce799c36cbb3f915ba822c371f12f3325385639a6dbc318ae780536fb8c` |
| Origin settlement | `e929f60983e65ba0cea914cf9a8c0be77e9446c198cb800cf0f8ac54b940ee26` |
| Handoff excerpt | `6f07b3091dd96128e7521c6efeb374c75df3a7e4e5542f830b6eb2b38a58de1d` |
| Handoff offer | `90737d19f6be8a1c89ba6ed784403ce968f18af80847846b586edf92807426e7` |
| Successor acceptance | `a1c1780c93ab1392d690edadccbb7404b54245345efa160a0a0ede5e50ab1a15` |
| Recorded handoff and recovered copy | `ec901fe6894a986b58a16ca1046348f85797153628ca5e7f88c11d009ba120bd` |
| Successor follow-through record | `49170e1c7e35a9985948fe672092ac9177433da1f646094fe8aa42ead8686397` |
| Stale start request | `af1b39def6c268c59911a21207e5f2457add31b5caf37f0709c43ac052d7a96e` |
| Stale request route proof | `1cdb5e22cba1a3c61946c06e3f3302b127837a968f16359b555f08702b49ff03` |
| Signed stale refusal | `8b69f997161523dc324558c8c3c133fbb28cd331a284db082cbd3a725b0d8bd9` |
| Stale refusal verification result | `e033b2957a3c84d0fee5a4e9e674a733dc2004c5fe316ddf3f5bec2bcd2e247b` |
| Observer watcher log | `fcc32ef6a55ddf20b26ab122968df4ecbbda51f60c7b371ebd1997c320becc24` |
| Observer anchor verification result | `b7456a4b9ddc8c3965ae050535a545310ec5da9f23827a65a4e4d4b8852d2d03` |

| README bytes | Length | SHA-256 |
| --- | ---: | --- |
| Before | 3,092 | `1a2a4ee663eb30636ab5a8ae71761a53e26fc9a7066335c3ab0be4190e5d8a5e` |
| Appended suffix | 77 | `45beec75cf64cb8b5fd1d6342b138d29d8c7b1f04d825e8a61276dc915c3e190` |
| After | 3,169 | `d0c54a029fd6539d5e0eb65d91925ee0460595cb443af30e09f0d36efc012cb4` |

## Limitations and anomalies

- The observer ran under a separate OS account with a separate key and terminal session. The executor had passwordless sudo, so the pilot provides no technical isolation from that account. The successor's separate key and session shared the owner's OS account, which weakens handoff independence.
- The route attestations record the automated observer's mechanical checks of the inputs and exchange. The observer's direct README readback supplies the independent effect evidence. The offline trial disabled origin forwarding for its request while retaining the paired transport for delivery of the refusal.
- The final permissions check recorded README mode `0600`. The original checkout preparation recorded the same numeric mode, and the receiver copies the original file permissions onto the staged file before renaming it. The run replaced the inode and verified observer readability after replacement. The recorded numeric modes do not establish a mode regression. The check did not compare a complete ACL snapshot immediately before and after replacement.
- The external wrapper exited 1 after a successful stale-denial verification because it treated an optional JSON field as required. The follow-up read-only audit used the existing records. No stage was rerun.
