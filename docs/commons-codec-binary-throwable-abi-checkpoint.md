# BinaryCodec: verified Throwable and source ABI batch

This batch repairs source constructor naming, inherited interface call names,
and native Throwable cause initialization. BinaryCodec delivery remains active;
its erased-array allocation failures are the next batch.

Source constructor ABI now takes precedence over unrelated external classes
with the same simple name (Apache and HTSJDK both define BinaryCodec).
Synthesized inherited interface contracts retain their actual parent declaration
ABI. Genuine external constructor arity names and explicit source overrides are
preserved.

Native Throwable causes now share a once-initialized slot across aliases,
distinguishing open, initialized-null and initialized-value states. Checked
`initCause` preserves receiver/cause identity, argument evaluation order and
validation order. Constructor lowering retains the selected overload's state;
implicit SOURCE constructors and inherited text preserve the dynamic class.
Known SOURCE virtual text callbacks without native projection produce an explicit
implementation-repair diagnostic. This is a missing native implementation, not
an inherently untranslatable Java feature. Missing ancestry cannot prove callback
absence. The broader pre-existing cause-constructor virtual-text gap is unchanged;
the two Codec exception classes do not declare such overrides.

## Verification

The exact normal producer pair is in
`/big/temp/java2rust-codec-binary-throwable-abi-build-20261203-r4/target/debug/`:

* CLI `new-java2rust`: `14411e377a315c8fb7f923dd79dc12aa00410c869c57585cf7b55842ee404c62`.
* Regular `libnew_java2rust.rlib`: `7eaf55b59d4c45181074e7c680e22c1c27e8aa43ea150cdf4bb444de34ec8cd4`.

All 19 compiler contracts passed, the normal build passed, and the four native
hosts for cause initialization, runtime identity, SOURCE birth and checked casts
passed (five native cases). The source-owner host initially failed because its
older recipe omitted original analysis. Both old and new producers emit the same
fatal constructor-frame refusals in that mode; this is not a new regression.

Only its two helper requests changed to the established original-analysis recipe.
Java fixtures and assertions stayed identical. A guarded recovery reused the same
CLI/regular-rlib pair and passed both owner cases. Final guards and child reaping
passed in both runs. Standalone hosts used `RUST_MIN_STACK=8388608`.

The original R4 result remains `FAIL_PRESERVED`:
`/big/temp/java2rust-codec-binary-throwable-abi-component-20261203-r4/RESULT.json`,
SHA-256 `3753489d2cf94e5415c5f6dd823071f49e6d2029e9834dfb1b2a61a53e8598f7`.
The separate recovery passed:
`/big/temp/java2rust-codec-binary-source-owner-recovery-20261203-r1/RESULT.json`,
SHA-256 `ac9acda591a7fa270efec76d1c2cccc008a649816138171f2ff55f504fe5020e`.
The reviewed combination covers 19 compiler contracts and seven native cases;
all 613 normal compiled repository inputs still match. No historical receipt or
whole-corpus acceptance flag was relabelled.

The pinned BinaryCodec observer now records 6,633 original-Java rows. The fixed
native parity recipe checks the exact nine-file production pin/census and exact
output; its guard tests pass. Full BinaryCodec native compilation/parity still
requires the array batch, followed by declaration/runtime/dependency review and
appropriate RNG/Ranking preservation.

The unverified unrelated array-element-erasure candidate and the new mixed-array
diagnostic fixture remain outside this commit. No pinned Java or generated
algorithm body is changed.
