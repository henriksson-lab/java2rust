# Proposed next delivery: Commons Codec XXHash32

Selected at the user's request on 2026-12-04. Hex remains incomplete; preserve
its changes, diagnostic evidence and open repairs. This document does not claim
that the goal service has switched targets.

Deliver complete native Rust translation of Apache Commons Codec 1.17.1 digest/XXHash32.java at untouched commit 965109705c5236b05011e1c45f47d991abfa521e, with root and digest package-info.java as the proposed three-file production packet; first verify the exact source/member/resource census and dependency closure. This replaces Hex as the next delivery target; Hex remains explicitly incomplete and all its work/evidence must be preserved. Do not expand to other digest algorithms. Establish an authenticated current generation/whole-packet compilation baseline and independent original-javac declaration census before repairs. Audit actual generated failures and minimal correct Rust rewrites through storage, signatures, producers and consumers; classify local fixes, cross-function contracts and representation redesigns and surface substantial gaps upfront. Implement general translator/runtime repairs only, never edit pinned Java/generated algorithms or substitute a handwritten hash. Native delivery must use no JVM, JNI, Java subprocess or untranslated production algorithm; original Java is a separate oracle. Audit every production declaration, both constructors, all methods and JDK Checksum inherited/default entry paths. Verify wrapping int arithmetic, unsigned shifts/rotation, little-endian loads, mutable field arrays, constructor chaining, System.arraycopy and Checksum interface dispatch. Require repeatable original-Java/native parity using thin callers over empty/all-byte/deterministic randomized inputs, seeds including signed extremes, block boundaries 15/16/17 and 31/32/33, single-byte versus bulk and arbitrary chunking, nonzero offsets, interleaved getValue, reset/reuse, null/invalid ranges/zero-negative lengths and state after failure; preserve actual Java behavior rather than normalize it to an ideal hash specification. Whole generated packet must compile; no dropped declarations, production stubs or disguised unsupported paths. Use parallel semantic reviews and focused tests, coherent batches before expensive checks, serial heavy builds with disk monitoring, authenticated producer/source provenance and RUST_MIN_STACK=8388608 for standalone libtests. Preserve completed BinaryCodec, RNG client-api and Ranking with justified regression checks; preserve unrelated unverified array-erasure candidate. Stage and commit only coherent compiling verified fixes and reusable tooling, with evidence/limitations and a handover.

Selection evidence: inspection of the pinned class shows one production class,
no additional Codec class dependencies, primitive arithmetic, retained mutable
byte/int arrays, two chained constructors, and the JDK Checksum interface.
The proposed packet includes root/digest package-info.java; verify this closure
and resource requirements during entry preparation rather than assuming them.
No translation baseline or feasibility result for this packet is claimed yet.

Hex handoff boundary: the last full owning-contract run is
`/tmp/java2rust-codec-hex-owning-component-20261204-r2/RESULT.json`,
FAIL_PRESERVED with guards true and children reaped. Twenty compiler contracts,
native String-byte factory and field-array snapshot probes passed; native
Object-super-text compilation failed with six errors. The source freeze is
released. In-flight agents were asked to finish only coherent existing edits
and record status, without builds or widening scope. Static-constant phase
integration, other Hex runtime boundaries and full Hex parity remain unfinished.
