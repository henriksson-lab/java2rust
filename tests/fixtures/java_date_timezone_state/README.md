# Shared timezone defaults before Locale initialization

These internal contracts exercise `JavaDateTimezoneDefaults` independently of a
Locale environment, then attach the same owner through `new_with_timezone`.
They verify lazy source calls, retained source/state lifetime, clone aliasing,
late FORMAT initialization, existing snapshots and generation-based retry of
both obsolete values and obsolete failures. A timezone-only callback panics if
any FORMAT locale request occurs.

The source trait is the existing internal platform configuration seam. These
tests do not admit Java TimeZone/Locale facades, native boot discovery, Date or
SimpleDateFormat. Existing four DateEnvironment contracts remain required after
the extraction; they are not copied or weakened here.
