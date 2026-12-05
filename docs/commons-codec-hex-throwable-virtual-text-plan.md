# Next Hex batch: native Throwable virtual text

Current repair checkpoint: [cause-text integration](commons-codec-hex-throwable-text-checkpoint.md).
The original cause-only mismatch is repaired and current full Hex V5 parity
passes. Getter/super-family paths and runtime/body admission remain open; the
plans and failure descriptions below are historical architectural evidence.

Status as of 2026-12-05: native cause-only constructor mismatch is reproduced
(Java0/native1) with untouched Codec exception sources and a thin source caller.
See [the verified metadata checkpoint](commons-codec-hex-native-value-checkpoint.md)
for current evidence. The two architectural audits below predate that execution;
their “unexecuted” statements describe their original audit stage. They remain
implementation plans, not proof of a repair. No JVM or algorithm shim is allowed.

# Throwable cause-constructor virtual text: full-path repair plan

Read-only architectural audit; no emission, build or implementation from this note. Frozen authority: `/tmp/java2rust-codec-hex-buffer-original-component-20261205-r1/source`; normal CLI SHA256 `e1c7b75677f074a2f555253c9c3b8497390048ce9a4b2f482b238f3fddec5c37`.

## Boundary and classification

Known SOURCE Throwable.toString/getLocalizedMessage/getMessage implementations can be translated to native Rust. The gap is a **cross-function execution-protocol contract**, with constructor/result effects and retained original-owner dispatch. It does not need a JVM, rewritten Codec algorithm, arbitrary reflective loading or a new object representation.

The cause-only path `lower.rs:32324,32400–32423 → JavaException::from_cause_constructor` derives the message through the infallible stored-base `JavaException::to_string` (`java_exception.rs:294,326,347`). That path has no SOURCE virtual callback. Existing SOURCE inherited-text support deliberately diagnoses known getter overrides (`lower_source_throwable_display.rs`), and initCause similarly rejects their absent callback projection (`lower_native_throwable_init_cause.rs:423–548`). Consequently, current rejection and silent-base-format risks must be separated by a focused baseline before repair. No runtime failure is claimed here.

## Reusable machinery

- `java_exception.rs:102–121`: compiler-owned export retains an authenticated Arc SOURCE owner and original identity. Its embedded native base remains free of the owner back-edge.
- `lower.rs:9058–9071`: From<Arc<SOURCE>>/From<&Arc<SOURCE>> exports first clone the native base, release payload loans, then attach the original owner. Preserve this order.
- `lower_source_throwable.rs`: current ancestry/emission/native-backend and owning-endpoint proof; reuse it rather than class-name inference or an Any downcast alone.
- `stdlib.rs:18957`: `java_source_object_string_result` returns `Option<Result<Option<logical String>, JavaException>>`.
- `stdlib.rs:20950–21018`: checked source string downcast arms invoke exact emitted `*_with_outer` endpoints on cloned original headers, and `IntoJavaErasedObjectStringResult` normalizes nullable/plain/Result source returns. Reuse this pattern for getter operations.
- `lower_source_throwable_display.rs:classify/protocol_body/inherent_expr`: explicit boundary between inherited native Throwable text and source override execution. This needs extension, not deletion of its safety checks.
- `constructor_result_graph.rs`, `callable_analysis.rs`, `exception_plan.rs`: existing exact constructor targets, Result propagation and `VirtualObjectDispatchThrow` reason.

## Smallest coherent operation protocol

Add a shared authenticated Throwable-text operation plan with three virtual slots:
`ToString`, `GetLocalizedMessage`, `GetMessage`. Resolve the actual original SOURCE endpoint, inherited implementation and emitted owning header from the current whole-packet census and facts. The same plan must drive runtime registry emission, lowering and fallibility selection.

Keep native nonvirtual stored-state operations distinct:

1. Virtual ToString calls a selected SOURCE override when present.
2. Inherited native Throwable.toString executes the JDK algorithm using the *most-derived receiver's virtual GetLocalizedMessage*, then combines actual binary class name and optional message.
3. Inherited native GetLocalizedMessage invokes virtual GetMessage on that same receiver.
4. Inherited native GetMessage reads the stored optional message.
5. A Java super call starts at its selected inherited implementation but preserves virtual nested calls. Thus `super.toString()` must not redispatch ToString recursively; `super.getLocalizedMessage()` may still dispatch an overridden GetMessage, while `super.getMessage()` reads the native base.

An exported JavaException can privately dispatch through `original_source_owner.owner.as_ref()`; that Any payload already contains the exact Arc<SOURCE> expected by generated checked registries. No public cap extraction API or strong callback closure inside the embedded base is necessary. A present authenticated SOURCE owner without its selected emitted operation is a compiler/native invariant failure, not permission to fall back to stored text. Metadata/owner identity alone does not grant executable method dispatch.

Do **not** make an exported native base's generic to_string simply call the SOURCE registry while leaving SOURCE inherited fallback calling that same base.to_string: that forms infinite recursion. Separate checked virtual operations from the nonvirtual native algorithms explicitly.

Every user method runs after releasing Rust payload/state loans. Existing `*_with_outer` endpoints retain receiver ownership and permit reentry. Keep any genuine Java monitor semantics separate from Rust mutex loans. Never write the exported owner cap or an owner-capturing callback into its own embedded base.

## Checked constructors, errors and consumers

Provide a checked cause constructor, conceptually:

```text
from_cause_constructor_result(class, cause)
    message = cause == null ? null : virtualToString(cause)?
    return initializedCauseConstructor(class, message, cause)
```

Preserve nullable virtual toString results as a null message; do not convert them to the literal text "null". Preserve raw UTF16, original String headers and the original cause identity. A throwing callback propagates the original JavaException completion; the wrapper and later field initializers/body effects must not appear successful.

Use a positive exact constructor-signature selection for `(Throwable)`, not the current heuristic "one argument whose expression looks Throwable-shaped" or an owner/arity-only fact. `AssertionError(Object)` is a counterexample: `(Throwable)null` resolves that Object-detail constructor and has different message/cause semantics. Source/String `(String)null` constructors must retain their open cause state; cause-only null constructors close it.

Seed the checked operation at both direct `Expr::New` and source `Stmt::ConstructorInvocation` sites. The generic statement-effect walker currently visits only super/this argument expressions; `super(cause)` performs the callback *inside the constructor*, so an argument-effect-only repair misses it. Propagate through exact source constructor keys, `this(...)`/`super(...)` delegation, `constructor_result_graph`, constructor success wrapping, call sites and try/catch/finally.

A conservative checked Result ABI for selected native cause-only operations is preferable to deriving infallibility from checked-exception declarations: toString may throw RuntimeException or Error. Reuse `VirtualObjectDispatchThrow` or introduce an equally explicit operation reason, but lowering and the effect solver must select from the same semantic plan. Never emit `unwrap_or_else` that turns a user callback Err into a Rust panic merely because its caller was incorrectly inferred plain.

Also route initCause overwrite-error formatting through checked virtual cause text before removing its existing virtual-domain refusal. Its current message builder calls `cause.to_string`; a source callback may run or throw there too. Keep overwrite-before-self-causation order and OnceLock publication behavior. Native diagnostic Display/Debug/class-init bookkeeping need an explicitly nonvirtual stored-state formatter; they cannot absorb arbitrary Java failures through Rust fmt::Result. Java-level logical text operations should use the checked path rather than silently using those diagnostics.

## Minimal regressions before broad parity

1. Cause-only constructors of both pinned source exception types with a named SOURCE cause overriding toString; counter increments once, exact raw UTF16 message and retained cause identity.
2. Same actual cause through a native Throwable/Exception formal and through an inherited SOURCE parent override; dispatch remains most-derived.
3. No toString override, but GetLocalizedMessage override; then GetMessage-only override. Check correct JDK prefix, exactly-once effects and null/empty distinctions.
4. toString returning null gives null wrapper message, not text "null".
5. toString throwing a native RuntimeException and a retained SOURCE exception sentinel. Typed catches recover the original sentinel; finally runs; wrapper post-super field/body effects do not run.
6. Source override calling super.toString with overridden localized/getMessage getters: no recursive redispatch; nested virtual getter selection remains correct.
7. Reentrant callback mutating SOURCE fields and reading getCause/getMessage through aliases; no held payload loan or identity replacement.
8. Delegating source wrapper constructors using this(cause) and super(cause), plus a forwarding caller and a matching try/catch. Verify solved Result ABI and emitted producer/consumer signatures.
9. Native nonoverride causes, null cause, `(String)null`, message+null-cause, repeated initCause and rejected self-cause preserve their distinct open/closed state.
10. Negative semantic authority checks: stale SOURCE census, foreign/native override, duplicate leaf names, absent owning endpoint and non-Throwable classes cannot acquire these callback slots by spelling.

Baseline these with the exact current producer before edits; retain compilation/refusal failures distinctly from observed runtime mismatches. Keep pinned Java untouched and use actual source exception constructors through thin callers. This is general translator/runtime work, not a handwritten constructor/Codec substitute.

## Consumer checklist that must accompany the protocol

`lower.rs::lower_lossless_append_text_value` (around133980) explicitly treats a physical JavaException as an infallible native append leaf. `JavaAppendValue for JavaException/&JavaException` in java_exception.rs also calls native to_string. Those are not suitable Java logical-text routes when the envelope can retain SOURCE virtual callbacks. Route Java concatenation/Object append through the checked text operation before appending the produced logical String. Do not silently run a fallible callback inside an infallible Rust append trait.

Add a checked native JavaException branch to erased Object stringification, forwarding through its retained original owner; passing the native envelope itself to the existing SOURCE Any registry will not downcast to the retained Arc<SOURCE>. Audit direct native Throwable.toString/getLocalizedMessage/getMessage calls, String.valueOf(Object), concatenation, Object StringBuilder/PrintStream boundaries and initCause diagnostic construction for this same selection. Existing stored-state Debug/Display remains a separate native diagnostic operation.

The nullable result shape is already modeled in stdlib.rs::native_throwable_accessor_contract (around5951). Extend its native execution/effect mapping consistently; nullable String does not mean infallible callback. This is another reason to share a typed operation plan instead of adding only a new runtime helper name.


# Native Throwable constructor signature authority

Preparation update (2026-12-05): immutable original constructor metadata now
survives raw binding/prepared replay; checked runtime text slots use a function
pointer on the exported owner cap rather than a global dispatcher dependency.
Four compiler contracts and five isolated runtime tests pass. Current-body replay,
actual SOURCE endpoint certification and effect/lowering activation remain open.
See [the exact checkpoint](commons-codec-hex-constructor-selection-checkpoint.md).

Read-only lookahead during the R4 freeze. The authenticated cause-text failure belongs to historical producer `e1c7b75677f074a2f555253c9c3b8497390048ce9a4b2f482b238f3fddec5c37`; the new R4 producer hash is pending. No new emission, compilation or observation run was performed for this note.

## Verified existing evidence and gaps

| Layer | Existing concrete evidence | Limitation |
|---|---|---|
| Original javac producer | `original_java_authority/OwnedBindingAnalysis.java::emitConstructorEdge` emits `CONSTRUCTOR_EDGE_V1` with exact selected owner/module, declared-erasure descriptor, origin/access flags, caller declaration and original site. `visitNewClass` and explicit this/super visitors call it in the normal scanner. | This is declaration/access evidence, not native execution or allocation authority. Named-caller constructor edges exclude field/block initializers. |
| Validated constructor rows | `constructor_selection.rs::VerifiedConstructorSelection` exposes target binary owner/module/origin, descriptor, optional SOURCE target IDs, original caller and site. `constructor_new_selection` and `constructor_chain_selection` validate source bookends and reject ambiguous rows. | Native lowering currently does not retain this constructor catalogue; existing consumers are chiefly JVM scaffold planning. Reusing the metadata does not require using that backend. |
| General NEW executable rows | `executable_selection.rs::VerifiedExecutableSelection` and `constructor_new_selection_in_context` cover NEW in named methods/constructors, field initializers, static blocks and instance blocks. These already carry exact selected descriptor/owner/module/origin. | Native consumers need the current original context/site join. `NewExprOrigin` has a source span but no constructor-selection token of its own. |
| Native IR resolution | `ResolvedConstructor` holds owner, params, coercions and optional `SelectedInvocation`; that invocation is explicitly documented as a SOURCE resolver proof. | Strings/params are not an original native JDK overload receipt. Native super targets may have no SOURCE candidate and leave `resolved=None`. |
| this/super IR | `Stmt::ConstructorInvocation` holds kind, args and optional resolved constructor. | It has no original site/origin field. Original constructor declaration ID + unique chain kind already locates the owned explicit chain observation; no synthetic span is necessary. |
| Current lowering | `lower.rs::lower_platform_exception_constructor` decides cause-only from one actual argument's Throwable-shaped type. | Actual argument type is not the selected formal signature. It conflates native constructor semantics and must not become the new authority. |
| Result graph | `constructor_result_graph.rs` traverses SOURCE constructor targets and respects solved callable effects. Its external fallback is owner+arity, and the generic statement-effect walker visits only this/super argument expressions. | Owner+arity cannot distinguish String/Object/Throwable overloads; a callback executed inside `super(cause)` is not an argument-expression effect. |

## Minimal proposed API and data flow

1. During existing exact raw-unit binding, use the owned original context's `with_planning_queries` bookends to capture immutable constructor selections. Reuse general NEW executable selections for all original executable contexts; reuse constructor-chain selections for explicit this/super. Add selection-only PlanningQueries accessors if needed, rather than coupling native selection to the optional JVM argument-adaptation profile.
2. Retain a small `PreparedConstructorSelections` catalogue alongside `PreparedOriginalTypeUnits`/its census: NEW keyed by original executable context + original New span; explicit chain keyed by original caller constructor ID + This/Super. Store exact target origin/owner/module/declared descriptor and SOURCE target IDs. Mint rows only from verified owned observations. No metadata supplied as caller JSON or reconstructed from rendered names.
3. Query through a borrowed current lease, checking the original unit/caller, current declaration census, selected source-emission scope and actual expression/chain structure after authorized compiler renaming. A copied span or public `ResolvedConstructor.params` alone is not enough. Missing or ambiguous evidence remains an explicit repair diagnostic; never guess from the cause's type or a `new_1` Rust name.
4. A shared `NativeThrowableConstructorPlan` consumes that declaration receipt plus current native backend/constructor implementation authority. Its semantic role distinguishes native `(Throwable)` cause construction from `(String)`, `(String,Throwable)`, Object-detail, and SOURCE constructor targets. This plan feeds both exception/effect analysis and lowering.
5. Seed the owning SOURCE constructor's effect at its selected native super-call statement; propagate through exact SOURCE this/super/new graph edges. Direct native NEW seeds its actual caller. Lower the same selected cause operation through the checked virtual-text constructor API and propagate Result. Do not mark a SOURCE one-Throwable-argument constructor as a native cause constructor: execute its original body and obtain effects from its eventual selected delegation.

Useful proposed interfaces:

```text
prepared.constructor_new(current_context, current_new) -> lease/diagnostic
prepared.constructor_chain(current_ctor, kind, current_stmt) -> lease/diagnostic
native_throwable_constructor_plan(lease, current_backend_facts) -> selected native role
```

A native `(Throwable)` execution contract still needs implementation proof; an observed javac descriptor does not certify forwarding constructor behavior. Existing `native_exception_message_constructor_is_transparent` is bounded evidence, not permission to treat every Throwable subclass constructor identically.

## Distinction that must survive every stage

- `new Exception((Throwable)null)` selects `java.lang.Exception`, CLASS, `java.base`, `(Ljava/lang/Throwable;)V`: null message, initialized null cause.
- `new AssertionError((Throwable)null)` selects `java.lang.AssertionError`, CLASS, `java.base`, `(Ljava/lang/Object;)V`: Object-detail behavior, not the Throwable-only contract. In particular, its null detail text/cause-initialization behavior differs.
- `new Exception((String)null)` selects `(Ljava/lang/String;)V`: null message with open initCause state.
- `this(cause)` selecting a SOURCE constructor must retain its exact SOURCE declaration ID/body even when its declared erasure also happens to be `(Throwable)V`.

## Observation-profile decision

The required declared descriptors and module/origin/caller evidence already exist in the normal owned protocol. **No javac observation widening is justified just to distinguish these overloads.** The immediate gap is native ingress/storage/current replay. General NEW rows already cover initializers; chain rows already cover explicit super/this. If implementation later needs currently absent argument conversion or generic adaptation evidence, first census every newly eligible type/return operand and run authenticated protocol-only preparation before widening that separate profile.

Before implementation, add protocol-only assertions on pinned inputs for the three exact overloads above, explicit SOURCE this/super, NEW inside a field/block initializer, forged/duplicate site refusal, and rewritten arguments with a copied origin. Then add focused constructor Result/catch/finally tests and preserve the original cause-text failing receipt. This note does not claim those new assertions have run.
