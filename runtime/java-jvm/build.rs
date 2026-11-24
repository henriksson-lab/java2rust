use std::{env, path::PathBuf, process::Command};

fn run(command: &mut Command) {
    let status = command
        .status()
        .expect("execute native JVM bridge build tool");
    assert!(
        status.success(),
        "native JVM bridge command failed: {command:?}"
    );
}

fn main() {
    assert_eq!(
        env::var("CARGO_CFG_TARGET_OS").as_deref(),
        Ok("linux"),
        "the JVM bridge currently supports Linux JNI layouts"
    );
    for name in ["JAVA2RUST_JVM_JDK", "CC", "AR"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    for file in ["native/bridge.c", "native/bridge.h"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let jdk = PathBuf::from(
        env::var_os("JAVA2RUST_JVM_JDK")
            .expect("set JAVA2RUST_JVM_JDK to the intended JDK 19 or later"),
    )
    .canonicalize()
    .expect("canonical JDK root");
    let server = jdk.join("lib/server");
    assert!(
        server.join("libjvm.so").is_file(),
        "JDK must contain lib/server/libjvm.so"
    );
    assert!(
        jdk.join("include/jni.h").is_file(),
        "JDK JNI headers are required"
    );
    println!("cargo:rustc-env=JAVA2RUST_JVM_BUILD_JDK={}", jdk.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let helper = PathBuf::from("native/java/java2rust/jvm/runtime/CallerFrames.java");
    println!("cargo:rerun-if-changed={}", helper.display());
    for tool in ["bin/java", "bin/javac", "lib/modules", "release"] {
        println!("cargo:rerun-if-changed={}", jdk.join(tool).display());
    }
    let helper_out = out.join("caller-helper");
    std::fs::create_dir_all(&helper_out).expect("helper output");
    let mut javac = Command::new(jdk.join("bin/javac"));
    for variable in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        javac.env_remove(variable);
    }
    run(javac
        .args([
            "-J-Xss8m",
            "-g:none",
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-classpath",
            "",
            "-sourcepath",
            "",
            "-d",
        ])
        .arg(&helper_out)
        .arg(&helper));
    run(
        Command::new(env::var_os("CC").unwrap_or_else(|| "cc".into()))
            .args([
                "-std=c11", "-Wall", "-Wextra", "-Werror", "-fPIC", "-pthread",
            ])
            .arg(format!("-I{}", jdk.join("include").display()))
            .arg(format!("-I{}", jdk.join("include/linux").display()))
            .args(["-c", "native/bridge.c", "-o"])
            .arg(out.join("bridge.o")),
    );
    run(
        Command::new(env::var_os("AR").unwrap_or_else(|| "ar".into()))
            .arg("rcs")
            .arg(out.join("libjava2rust_jvm_bridge.a"))
            .arg(out.join("bridge.o")),
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=java2rust_jvm_bridge");
    println!("cargo:rustc-link-search=native={}", server.display());
    println!("cargo:jvm_library_directory={}", server.display());
    println!("cargo:rustc-link-lib=dylib=jvm");
    println!("cargo:rustc-link-lib=dylib=pthread");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", server.display());
}
