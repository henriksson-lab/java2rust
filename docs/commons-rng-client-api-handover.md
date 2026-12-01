# Commons RNG client-api handover

Implementation checkpoint: `0310bc2`. **Full reviewed native delivery passed on 2026-12-01.** The final evidence and handover commit records the completed delivery.

The scope is all eight production files of Apache Commons RNG 1.6 client-api at `618490cf3f072ddc327de90109fac04f404831cb`, including package metadata, 118 declarations and every private/default/nested algorithm. Follow [the delivery goal](commons-rng-client-api-delivery-goal.txt). Do not expand to RNG Core/Simple/Sampling or unfinished Commons CLI.

## Verified execution

- The normal producer checkpoint is `/big/temp/java2rust-a1094-rng-source-local-native-r1`. Its 13 native hosts and 93 compiler contracts passed, with final guards and process reaping verified. The maintained orchestration runner also passed 12 guard tests.
- All three fresh worlds passed complete nine-input generation, whole-crate Rust compilation, and independent original-Java/native-Rust parity. Every world contains the unchanged eight production files plus its exact observer. Generation, parse, unsupported-production, stub-constant and invalid-pattern counts are zero.
- The native programs ran directly with an empty `PATH`, invalid `JAVA_HOME`, and `RUST_MIN_STACK=8388608`. Recorded ELF dependencies contain only system libraries. Original Java compilation/execution was a separate oracle operation.
- All five fresh Ranking preservation modes passed on the same producer: matrix (207 rows), functional, random, boundary and reentry. This preserves the accepted `83dff11` inputs and behavior.

The three-world sequence has finished. Its receipt is `/big/temp/java2rust-a1095-rng-driver/RESULT.json`, SHA-256 `2aece218a8a11ce17dec8691471e3162227958197ae84d845655fdf159fd0aae`.

| World | Baseline receipt SHA-256 | Parity receipt SHA-256 |
| --- | --- | --- |
| stream | `f5355c23aef1dba43b9a9ad5a7f141de92e530983487ad90a9a443c194e1745e` | `5fe5e1606f86db350ab35e0b1c0bed2fe04b08bc6727bf93624ef23380e1049b` |
| provider | `5421711876b04c0dd32d33a5cb012e53ae42381e8574f1af67218f3b9a144c3c` | `779aa2580556a0ca74d10b68d25c86aaaf3eb0e069f25e526b86a4eb3a3760d4` |
| scalar | `a2978636e9f2f2b572292e9665cf4b8f2f8ec0938d2f9ca2a9a577e7cec826ea` | `423179930c11c0dd892a5a7acd5fd288c1cb0f18b073627c56ca07b277c1860e` |

Their directories are `/big/temp/java2rust-a1095-rng-{world}` and the corresponding `-parity` directory. Ranking directories are `/big/temp/java2rust-a1094-ranking-preservation-r1-{mode}-{baseline,parity}`. The aggregate Ranking replay is `.tmp/a1095-ranking-five-mode-preservation.json`, SHA-256 `454a923434902933f1076fe671fa58e22f66d41448a4a935b384faf8963f9be4`.

## Review state

Current SOURCE reviews cover all 118 production IDs in each world (813 artifact references), all 130 explicit observer declarations and five derived constructors, and all 26 behavior requirements (42 world joins, 126 original references). Individual decisions are scoped to the exact analyzed AOT programs. Generated trait signatures can differ across worlds; adding Java callers or implementations requires fresh analysis and translation. These artifacts do not promise a stable Rust ABI for unanalysed Java or arbitrary foreign Rust implementations.

All three strict counter replays passed: stream 376 groups/547 occurrences, provider 349/434, scalar 328/405. Raw counts remain visible:

| World | Types / calls / no-op methods / no-op calls / upcasts |
| --- | --- |
| stream | `409 / 54 / 25 / 0 / 59` |
| provider | `317 / 31 / 27 / 0 / 59` |
| scalar | `290 / 31 / 25 / 0 / 59` |

Shared support is not approved merely because its bytes match older output. In particular, stream `Box<dyn Any>` SOURCE recovery is selected; the separate facade stubs are not interchangeable with that route. Typed reference arrays are present. Do not reuse historical claims that no reference arrays exist.

Mechanical packet checks and native dependency/resource audits passed for all three worlds. Each has 209 final manifest files, 12 dep-info files and 156 native compiler inputs. **There are 64 non-Rust resources per world: 60 charset tables and four date/text-case files.** They are native data, not Java bytecode. Packaging does not establish that every associated runtime API is selected by RNG.

## Final admission

The unchanged maintained checker returned `PASS_EXPLICITLY_REVIEWED_RNG_CLIENT_API_DELIVERY` with `native_translation_accepted=true`. The actual input and result are preserved byte-for-byte:

- [Trusted review](evidence/commons-rng-client-api-reviewed-delivery.json), SHA-256 `43aa6b5479cd92d517f9134a02abdc0e735cad67fd0d5d763c4bf6ce62a0dd11`.
- [Delivery result](evidence/commons-rng-client-api-delivery-result.json), SHA-256 `ef88b6d5be66a388968ad1d8a48f125e56cce735f02c34d00f8ad8873e2fca97`.
- [Requirement-by-requirement audit](commons-rng-client-api-completion-audit.md).

The sealed review binds 1,981 runtime/SOURCE-adapter/exclusion items and 91 initialization references across the three worlds. Each world considers all 91 original callable roots. Exact global array TLS macro provenance is supplemental manual evidence; ordinary runtime/SOURCE locator kinds were not widened. Full observer noncallable/derived mappings, all 64 native data resources per world, and full five-mode Ranking preservation are explicit manual obligations in addition to the checker.

Earlier diagnostic packet flags and intermediate candidate flags remain unchanged. The final Root approval layer and separate delivery result govern the completed review; historical or candidate false flags are not silently relabelled as accepted execution receipts. No required client-api delivery work remains.

Use the maintained `scripts/run_rng_client_api_delivery.py` for future complete three-world sequencing. It requires the authenticated normal component, exact result/role hashes, JDK 19, explicit Rust tools, fresh output prefix and an exact independently reviewed uncompiled-recipe delta. The completed run's delta was `.tmp/a1095-rng-reviewed-recipe-delta.json`; newly added documentation is a later uncompiled change, so that historical receipt must not be silently reused for a new run.

The self-contained [reproduction guide](commons-rng-client-api-reproduction.md) covers pinned preparation, normal-producer verification, full execution and explicit delivery review. Detailed audit paths and current agent responsibilities are recorded at the end of `.tmp/a1079-rng-seam-work-handover.txt`.

Preserve the unrelated unverified array-erasure candidate: its fixture/host and the single registration line in `scripts/verify-native-translator-contracts.py` remain outside the RNG commit. Keep pinned Java, generated bodies, build outputs and scratch evidence unchanged and out of commits.
