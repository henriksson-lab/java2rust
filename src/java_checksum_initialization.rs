// The pinned Checksum companion snapshots desiredAssertionStatus of its
// interface when Checksum initializes. Native launches use the default JDK
// system assertion profile (disabled).
static JAVA_CHECKSUM_INITIALIZATION: JavaClassInitializationState =
    JavaClassInitializationState::new("java.util.zip.Checksum");
static JAVA_CHECKSUM_ASSERTIONS_DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

fn java_checksum_ensure_initialized() -> Result<(), JavaException> {
    JAVA_CHECKSUM_INITIALIZATION.ensure_initialized_result(
        || {
            JAVA_CHECKSUM_ASSERTIONS_DISABLED.get_or_init(|| true);
            Ok(())
        },
        java_class_initialization_current_thread_name,
    )
}
