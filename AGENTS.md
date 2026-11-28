# Repository working rules

## Native delivery requirement (user correction, 2026-11-28)

- Delivered translated programs must run as native Rust without a JVM, JNI, Java subprocesses, or JVM-backed execution of production algorithms. Do not substitute the experimental JVM backend for Native translation progress.
- A missing translator/runtime implementation is a repair task, not a reason to declare a construct inherently untranslatable. Ownership, inheritance, generics, ordinary callbacks, arrays, exceptions, dates, URL parsing and known-class reflection can be implemented natively.
- If a construct requires executing arbitrary untranslated Java code supplied after translation, mark that open-world capability explicitly unsupported and explain the concrete code path and missing executable input. Do not silently fall back to Java or disguise unsupported functionality as an original Java exception, no-op, placeholder, or successful translation.
- Distinguish known compiled classes from arbitrary Java classpath loading. A metadata name table does not prove executable loading, class absence, constructor access, initialization, or allocation. Never infer ClassNotFoundException from spelling or an incomplete registry.
- Keep every production declaration in the audit, including rejected paths. Report unsupported constructs with their reason, affected entry points, native alternative and required deployment assumptions. Do not silently drop them or claim whole-corpus completion.
- Read docs/commons-cli-native-scope-correction.txt before continuing CLI delivery. Earlier JVM callback counts and parity runs are historical experiments and do not satisfy the Native goal.

## Parallel reasoning and planning

- The user explicitly authorizes proactive parallel agents for translator development and asks that tokens be treated as cheap. Use available agents for independent semantic reviews, architectural lookahead and identifying missing regression cases before expensive rebuilds.
- Split reviews across distinct contracts or failure families. Ask for concrete code paths, minimal counterexamples and whole-path rewrite plans; distinguish verified failures from hypotheses.
- Use `followup_task` to assign new work or restart an idle/completed agent. `send_message` does not restart a completed agent; reserve it for information during an active task and verify agent status before waiting on work.
- Coordinate implementation centrally and give agents read-only tasks while source guards or frozen-producer verification runs are active. Delegate edits only with clear file ownership and integration boundaries.
- Give diagnostic agents the explicit producer path and hash. Verify both before and after emission; do not assume `target/debug` contains the currently tested translator when builds use a separate `CARGO_TARGET_DIR`. Label historical producer evidence accordingly.
- Reconcile agent findings into coherent implementation batches and cheap contract tests before broad compilation/parity cycles. Parallelism must preserve pinned sources, evidence provenance and the existing correctness gates.

## Corpus feasibility and architectural planning

- For each new corpus, first establish a baseline and audit representative failing generated code before starting a fix campaign. If generation fails, diagnose that boundary first, then perform the rewrite audit as soon as output is available.
- Work out the smallest semantically correct Rust rewrites for representative failures, including the hardest ownership, aliasing, inheritance/generics and escaping-callback cases present. Trace the required changes through producers, storage, signatures and consumers; diagnostic counts alone are not a plan.
- Classify the required changes as local emission fixes, cross-function contract changes or representation/framework redesigns. Record concrete examples, expected rewrite scope, shared root causes and uncertainties, then choose coherent architectural batches from that evidence.
- Treat this audit as the entry gate for every new corpus: decide whether the current framework can express the required rewrites before committing to incremental fixes. If substantial redesign is needed, explain the evidence and proposed approach to the user upfront.
- Hypothetical generated-code corrections are diagnostic experiments only, never deliverables or substitutes for general translator fixes. Preserve Java semantics and keep pinned corpus sources untouched.
- Repeat the audit when new failure families appear or progress stalls. Surface substantial architectural gaps to the user instead of accumulating small fixes without a whole-path plan.

## Verification cadence

- The user authorizes staging and committing coherent changes once they compile. Verify the batch before committing and keep temporary build outputs, scratch evidence and pinned corpus inputs out of commits.
- Batch related translator fixes so that expensive compile and corpus-test cycles cover several coherent changes.
- While building a batch, use focused regression tests and cheap checks to catch failures early.
- Before widening an owned javac observation profile, census every newly eligible type in the actual corpus packet, including return operands. Distinguish lexical method/class variables, captured types, logical destinations and actual erasures. Use authenticated protocol-only analysis on pinned inputs before another normal producer build or broad parity run; label that evidence as preparation, not translation or parity.
- Run standalone libtest hosts with the established `RUST_MIN_STACK=8388608` recipe and record the actual environment in the result. A launcher that omits it is a recipe error; recover on the same artifact before classifying a regression. Diagnose overflows that occur with the established value rather than increasing it to obtain a pass.
- In generated-code assertions, locate the source owner's implementation before selecting a method. Shared runtime helpers reuse common method names, and emitted signatures may include lifetime or type parameters.
- Put standalone Rust test helpers in a probe-local module so they cannot collide with generated source-type aliases such as `Value`.
- Do not rerun the full real-world corpus after every individual fix. Rerun it after a substantial related batch, when a broad interaction needs verification, or when a fresh measurement is needed to choose the next work.
- Batching changes must not weaken correctness checks or replace focused regression coverage.

## Floating-point scope and prioritization

- Motivate floating-point corner-case work with actual production code paths and plausible workloads or a concrete downstream correctness need. An artificial stress input alone is not a reason to reproduce JVM-specific elementary-function rounding.
- Separate diagnostic stress results from acceptance requirements. Record unexplained differences, but do not automatically turn every extreme or ill-conditioned input into a blocking compatibility requirement.
- Preserve the distinctions between general arithmetic/runtime bugs, numerically significant behavior used by the corpus (including signed-zero branch cuts), and harmless implementation-dependent last-bit differences. Do not hide parsing, state, exception or algorithm bugs behind numerical tolerance.
