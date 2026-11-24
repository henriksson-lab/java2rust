# Original Date timezone display-name fallback

`DateZoneNameOracle.java` measures all26 admitted fixed Etc/GMT profiles absent
from the US600-row symbols table and legacy alias map. Seven zero/UTC/GMT aliases,
two actual Date(0) texts and seven second/sign edge observations bring the total
to42 output rows. `zone-name-expected.stdout` is byte-identical original output.
`zone-name-original-receipt.json` records the exact pinned JDK19 source/tool,
modules/tzdb/release guards, launch configuration and reaped children. The probe
uses Java8MB stacks and the controller records RUST_MIN_STACK=8388608.

All26 missing profiles are genuine fixed native zones. Positive Etc/GMT suffixes
mean negative offsets; negative suffixes mean positive offsets. Their English
SHORT display names are `GMT-HH:00` and `GMT+HH:00`, respectively. Thus the actual
Date(0) texts include `Wed Dec 31 23:00:00 GMT-01:00 1969` for Etc/GMT+1 and
`Thu Jan 01 14:00:00 GMT+14:00 1970` for Etc/GMT-14.

Exact original bytecode confirms TimeZone.getDisplayName first queries the name
provider. If absent, an existing ID beginning GMT followed by + or - is returned
unchanged. Otherwise it calls ZoneInfoFile.toCustomID with raw offset plus
getDSTSavings only for the requested daylight display name. No historical actual
offset is substituted for this raw/current-savings naming rule.

The custom-ID conversion first divides milliseconds by1000 with truncation
toward zero, then chooses the sign and absolute seconds. It emits GMT plus sign,
two hour characters, colon and two minutes, adding colon/two seconds only when
seconds are nonzero. Within the admitted native offset range this is normal
`GMT+HH:MM[:SS]` formatting. Raw999 and -999 both yield GMT+00:00; raw59999 yields
GMT+00:00:59 and -59999 GMT-00:00:59. Generic zero fallback is GMT+00:00, whereas
the genuine GMT aliases retain their provider display name GMT and UTC is UTC.

These observations justify the finite native Date name fallback without a new
name dataset or admission of arbitrary custom TimeZone implementations. Source
TimeZone overrides, arbitrary extreme SimpleTimeZone offsets, and process-default
mutation are outside this fixture's compatibility claim.

Reproduction uses the same pinned launcher flags as the adjacent Date owner
README, compiling this source into a scratch directory and running class
`DateZoneNameOracle`. No class files or bytecode transcript are committed.
