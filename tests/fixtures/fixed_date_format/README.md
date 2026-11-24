# Fixed formatter whole-path contract

`format_contracts.rs` joins the actual formatter, DateEnvironment, scanner,
zone context, hybrid/proleptic calendar kernel and retained Date owner. The
Unicode leaves are the actual Java UTF16/case-fold runtime sources and the
existing Java numeric BMP digit kernel. No host Unicode policy replaces them.

`cases.tsv` retains22 original entry rows plus81 calendar-profile rows from
the sibling `fixed_date_parser` fixture; `source-provenance.json` pins that input.
All102 nonnull rows compare exact milliseconds and recorded consumed/error
positions. The Java null row remains explicit and requires the later Java ABI
adapter; it is neither tested as empty input nor claimed accepted here. Success
creates the actual retained Date owner and checks its alias/Java-clone contract.

Gregorian and Buddhist profiles use the default hybrid calendar. Japanese cases
use the explicit test-only2019 era-start input and recorded compatibility-profile
mapping for ja-JP-u-ca-japanese. This does not establish arbitrary locale
extension resolution or freeze a production current-era initialization policy.
Resource, numeric and calendar policies are resolved explicitly by this probe.

`FormatterStateOracle.java` independently measures the retained-name sequence:
UTC-captured/Shanghai-live CST followed by an invalid year mutates the calendar;
changing live default to Chicago retains Shanghai CST priority. Numeric GMT does
not replace that captured calendar zone. `state-expected.stdout` is untouched
original output and `original-state-receipt.json` records guarded pinned JDK19
tools/modules/tzdb/source and reaped children, with explicit8MB stacks.

Example Rust host recipe from the repository root (scratch outputs only):

```sh
mkdir -p /tmp/fixed-date-format
rustc --edition=2024 --crate-type=rlib --crate-name=java_date_runtime runtime/java-date/src/lib.rs -o /tmp/fixed-date-format/libjava_date_runtime.rlib
rustc --edition=2024 --crate-type=rlib --crate-name=java_text_case_runtime runtime/java-text-case/src/lib.rs -o /tmp/fixed-date-format/libjava_text_case_runtime.rlib
rustc --edition=2021 --test tests/fixtures/fixed_date_format/format_contracts.rs --extern java_date_runtime=/tmp/fixed-date-format/libjava_date_runtime.rlib --extern java_text_case_runtime=/tmp/fixed-date-format/libjava_text_case_runtime.rlib -o /tmp/fixed-date-format/format-tests
RUST_MIN_STACK=8388608 /tmp/fixed-date-format/format-tests --nocapture
```

This is the internal algorithm/default/owner join. Constructor/provider
admission, real process boot, Japanese initialization clock policy and checked
Java exception/null adapters remain separate acceptance gates.
