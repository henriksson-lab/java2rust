# BinaryCodec native delivery completion audit

**Reviewed native delivery passed on 2026-12-03.** This is the complete nine-file BinaryCodec incremental slice.

The scope is Apache Commons Codec 1.17.1 BinaryCodec and its exact nine-file production closure at `965109705c5236b05011e1c45f47d991abfa521e`. All nine inputs are unchanged Git blobs; original resources and extra facts are zero. Whole Codec remains 80 production files and 128 resources and is not accepted by this slice.

| Requirement | Evidence |
| --- | --- |
| Fresh independent baseline and feasibility gate | `commons-codec-binary-entry-audit.md`; initial 14 generated Rust errors; original javac and census; subsequent actual-code audits before repair batches |
| Exact declaration coverage | Final original census: 7 types, 13 fields, 8 explicit constructors, 15 methods; one derived BinaryCodec constructor. Structured audit maps all 43 explicit IDs and the derived constructor to exact hashed generated files/symbols. Both package-info files are retained. |
| Whole-closure generation and compilation | Final ten-input packet (nine production plus observer), zero generation/parse/Rust/unsupported/stub/invalid-pattern errors; terminal guarded baseline |
| Native algorithms and semantic coverage | Independent selected-body review plus 6,633 byte-exact Java/native observations: all 24 callable roots, typed/Object/four-interface paths, all byte values, ordered and deterministic random arrays, UTF-16, partial groups, nonbinary input, null/invalid kinds, mutation independence, array kinds/identity, exception class/message/cause/state/timing |
| Correct runtime representation | General source ABI, canonical primitive-array headers, checked casts, factory births, identity and original Source exception ownership; compiler/native contract receipts and selected-runtime review |
| Native-only delivery | Native executable with empty PATH, invalid JAVA_HOME, 8 MiB Rust stack; source process/JNI inventory, Cargo dep-info and ELF dependency checks; original Java executes separately as oracle |
| Runtime data/dependencies | Complete final manifest and dependency review: 64 compiled native data files plus 15 packaged metadata files; no corpus resources or bytecode algorithm dependency |
| Preserve previous deliveries | All three RNG worlds and all five Ranking modes passed on the same final producer, with terminal guards and process reaping |
| Reproducibility and repository state | General fixes and reusable preparation/verification tools committed; exact producer roles/source guards; reproduction instructions and sealed source/runtime/preservation evidence accompany this audit |

Raw counters remain visible: 160 unmodelled-type occurrences, 20 unmodelled-call markers, 11 no-op-method regex matches, zero no-op call sites, and 59 upcast markers. The runtime audit distinguishes implemented Source transports and selected native helpers from unrelated shared scaffolding. Compilation or a diagnostic parity flag alone does not admit those unrelated APIs.

This is a closed analyzed AOT packet with its recorded native providers. Adding Java callers, subclasses, or implementations requires fresh analysis and translation; generated Rust signatures do not promise a stable ABI for arbitrary foreign implementations. Inherited stack-trace, serialization and unmapped JDK operations are not admitted by this source slice. Known Source virtual message getters currently require an owning fallible callback bridge and produce explicit implementation-repair diagnostics rather than fake stored-message success. Raw payload formatting without an original header and arbitrary Java supplied after translation are not accepted capabilities. No such rejected original production declaration exists in this nine-file packet.

Root admission combines the declaration map, independent body/runtime/data reviews, two guarded 6,633-row parity runs and all eight preservation results. Historical failures retain their statuses; no diagnostic receipt is silently promoted.

The explicit reviewed delivery is [sealed here](evidence/commons-codec-binary-reviewed-delivery.json), with its separate [delivery result](evidence/commons-codec-binary-delivery-result.json). The review SHA256 is `92f4f005ab3fef8da746f9def45519e17f34b1e9e06fd31a211bbd45c16ed1fb`; result SHA256 is `05929537e2c59fe1ed64863084740b348c915e4e1369226bbbbf140fca842d27`.

Independent [body review](evidence/commons-codec-binary-body-review.txt), [runtime/resource review](evidence/commons-codec-binary-runtime-review.txt) and [eight-world receipt index](evidence/commons-codec-binary-preservation.json) retain exact paths and hashes. The peer reviews remain labelled component reviews; the separate Root layer supplies delivery admission.

The final producer checkpoint is `/big/temp/java2rust-codec-throwable-display-component-20261203-r5`: ten compiler contracts and four native hosts/five cases passed. The canonical array batch is `/big/temp/java2rust-codec-canonical-arrays-component-20261203-r6`: 42 compiler contracts and eight native hosts/ten cases passed. The later batch changes Source display/result contracts and diagnostic erasure acknowledgement; the array producers/storage/signature implementation remains unchanged. Eight fresh RNG/Ranking worlds cover broad interactions on the final producer.

Final BinaryCodec baseline: `/big/temp/java2rust-codec-binary-entry-20261203-r5`. Parity outputs: that path plus `-parity` and `-repeat-parity`. Both independent original Java/native executions emit exactly 6,633 identical rows, empty stderr, and stdout SHA256 `28a2e57f62da369828ed1ee1cc1fd9cbfb5069f575cdec69c91f8d6eeb8e81e0`. Native ELF dependencies are `libgcc_s.so.1`, `libm.so.6`, `libc.so.6`, `ld-linux-x86-64.so.2`; source markers and actual dep-info exclude production JVM/JNI/Java subprocess execution.

The preservation driver is `/big/temp/java2rust-codec-final-preservation-20261203-r1-driver/RESULT.json`, SHA256 `4c6266b0ec84c99141edcb0cede4b0e4337f1e07c87cb2c2348ffe03ceae941d`. Scalar, stream, provider, matrix, functional, random, boundary and reentry all passed; reentry owns separate primitive/ranking launches. These preserve previously accepted client-api and Ranking behavior without replacing their earlier body admissions.

Implementation commits are `a2a6c46` (pinned preparation/baseline tooling), `4c849e1` (Source ABI/native cause state), `32d1602` (primitive array headers and String type tests), and `f37b9a5` (inherited display, exact Java names and erasure identity). Pinned Java and generated algorithm bodies were never patched. All builds were serial, large outputs used `/big/temp`, and standalone hosts used `RUST_MIN_STACK=8388608`. The unrelated unverified array-erasure candidate remains outside these commits.

No required work remains for this nine-file goal. Whole Codec, Hex/BaseN and unfinished CLI are not included. See [reproduction](commons-codec-binary-reproduction.md) and [handover](commons-codec-binary-handover.md).

Final mechanical revalidation compared the entire 212-file generated manifest, all 9 pinned Git blobs, every mapped symbol/hash, all 79 packaged data/metadata hashes and 1,233 recorded compiled dependency references across both producer roles. The current compiled source bytes match the verified producer. Documentation/registry-status updates do not alter those executable inputs.
