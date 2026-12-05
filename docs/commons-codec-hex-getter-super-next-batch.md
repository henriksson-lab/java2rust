# Hex next batch: SOURCE Throwable getters and lexical super text

Read-only source audit, 2026-12-05. No generated-code or runtime experiment was performed for these probes. Current producer was hash-checked at `/big/temp/java2rust-codec-hex-throwable-text-build-20261205-r4/target/debug/new-java2rust`: `cce8a53683a793a1d745291a249ea8a74c60404e0caa0c314470558120c84078`. Existing cause-constructor/initCause acceptance does not prove these paths.

## Confirmed source gaps

1. `src/lower_source_throwable_display.rs::classify` explicitly rejects SOURCE `getMessage`/`getLocalizedMessage` declarations, including inherited/known-descendant declarations. `inherited_throwable_text_refuses_exact_source_virtual_getter_callbacks` asserts this refusal. Its current `protocol_body` calls old infallible runtime `to_string`; `inherent_expr` reads borrowed `self.__java_super`.
2. `src/call_plan.rs` selects `CallTargetPlan::SuperBoundary` for resolved lexical super calls. `src/lower.rs::lower_external_super_carrier_call` (around 73092 at audit) lowers a direct external superclass operation to `self.__java_super.<rust_name>`. Old runtime `to_string`/`get_localized_message`/`get_message` read stored state. The separate `lower_source_object_text` selector admits only java.lang.Object, so does not implement native Throwable super text. This is a verified source path gap, not a measured generated/native failure for the probes below.

## Minimal original Java probes

```java
class Fault extends Exception {
    public String getMessage() { return "virtual"; }
}
class P { static String run() { return new Fault().toString(); } }
```

```java
class Fault extends Exception {
    public String getMessage() { return "virtual"; }
    public String toString() { return super.toString(); }
}
class P { static String run() { return new Fault().toString(); } }
```

Add localized getter override returning null, explicit super.getLocalizedMessage() with overridden getMessage(), and super.getMessage() with a different stored constructor message. Original Java is an independent oracle; delivered native execution must have no Java/JVM fallback.

## Coherent repair scope

- **Proof:** Share `source_throwable_virtual_text::prepare_current_contract` for exact original/current/body/ancestry/header/native-backend checks. Validate original declaration signatures and lexical selected owner, not snake-case names or runtime callback presence. Preserve full SOURCE census and known-descendant coverage; mutated bodies/headers/backend facts must decline.
- **Emission:** Mandatory `source_throwable_virtual_text::emit` must still certify all three selected owning companions from actual `SourceCallableEmissionInventory`, exact header join and nullable/Result ABI. Semantic preparation alone cannot publish an executable endpoint or successful whole packet. Retain its compile_error gate when any selected actual companion is absent.
- **Owning inherited consumer:** Replace old borrowed stored-base text with original-owner export followed by checked text dispatch. Existing owning object text protocol can carry `Result<Option<JavaExceptionText>,JavaException>` unchanged. No lossy/display text conversions. The original source owner cap must remain installed through callbacks, outside embedded-base state, without cycles.
- **Borrowed consumers:** Rust `Display` and inherent borrowed-payload fallback do not own a canonical source header. Do not recover ownership by cloning a payload/new allocation or invoke callbacks while a payload guard is held. Java execution consumers must use the certified owning companion/protocol. Audit fallback collection and `source_object_display_string_expr` call sites together so changing the owning protocol does not leave an executable borrowed shortcut.
- **Lexical native super selection:** Add an exact native Throwable text-operation selector before generic embedded external-super lowering. Require current authenticated body/type/lexical ancestry, default native selected backend, canonical `current_self_handle` and prepared text contract. Respect inherited copied bodies' declaring lexical owner and intervene only when Java selects the audited native body. Ordinary SOURCE-super implementations retain actual lexical SOURCE companion selection.
- **Lexical super execution:** Export most-derived original owner into JavaException before invoking a base helper, release payload loans before callback entry. Map super.toString to `base_to_string_result` (nonnull native body result); super.getLocalizedMessage to `base_get_localized_message_result`; super.getMessage to `base_get_message_result`. Bypass only the selected slot. Base toString invokes virtual localized getter, base localized getter invokes virtual message getter, base message reads stored state. Calling ordinary virtual to_string_result for super.toString would recurse into the overriding slot.
- **Effects:** Callback-bearing inherited text / super.toString / super.getLocalizedMessage need a conservative Throwable channel independent of native Java declared throws. Catching validation exceptions, RuntimeException or Exception does not absorb arbitrary callback Error. Preserve Result propagation through caller/constructor/initializer/lambda graph edges and actual companion signatures; no panic conversion. Native super.getMessage has no nested virtual callback, but receiver/other expression effects remain separate. Use semantic operation authority shared with lowering rather than a method spelling seed.
- **Physical results:** Keep exact logical JavaString/String and Option channels in shapes, signatures, producers, adapters and consumers. Preserve null as null for direct virtual getters/toString; apply Java concatenation/display null semantics only at the consuming Java operation, not globally.

## Focused regression matrix

- Inherited getMessage; inherited getLocalizedMessage; descendant override through source base and native Throwable/Exception envelopes; concrete and closed-enum source carriers.
- toString inherit + localized text/null/throw with deeper getMessage counter proving precedence and no unwanted calls.
- All three explicit super operations; superclass SOURCE override versus native body; copied inherited method preserving lexical super; no recursion.
- Return lone-surrogate UTF16, null, normal text, and throw exact Error/RuntimeException object; assert identity, evaluation order and one callback.
- Reentrant callback touching same owner/cause state demonstrates no live payload lock/loan during dispatch.
- Catch ISE/IAE/NPE and catch Exception still require Result for callback Error; catch Throwable handles the callback channel. Exercise callers without unrelated effects so broad fixture fallibility cannot mask the contract.
- Negative tests: modified current body, removed original getter, donated declaration ID, changed ancestry/header/storage/backend, absent canonical owning handle, missing actual companion, wrong companion header, wrong nullable or Rust Result carrier, missing co-emission/source declaration. Keep rejection explicit; never fabricate a Java exception or replace algorithm body.
- First establish authenticated original/native probe baseline, inspect actual generated owner method (not shared helper name), then batch general translator repairs and compile/parity. No whole-Hex completion claim from these focused probes.

## Unmeasured adjacent audit gap

Ordinary native-envelope getter calls may still select infallible `JavaException::get_message` and `get_localized_message` rather than the checked virtual methods. Those runtime APIs are visibly stored-state implementations; the exact generated call path and observable failure for a source-cap envelope have **not** been measured. Audit and probe direct/cast/field/array/native-envelope consumers before deciding scope. Do not report this as an established runtime parity failure.
