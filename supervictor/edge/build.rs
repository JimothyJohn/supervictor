fn main() {
    // Re-run when any compile-time env!() var changes.
    // Scans src/ for env!("VAR") patterns so new vars are picked up automatically.
    track_compile_env_vars();

    // Only use embedded linker scripts for ESP32-family targets
    let target = std::env::var("TARGET").unwrap_or_default();
    // Enable builds on both desktop and embedded. Xtensa links through
    // xtensa-esp32-elf-gcc, which lacks lld's --error-handling-script, so
    // the old linker_be_nice() hint hook is gone; riscv (ESP32-C3) links
    // through rust-lld as usual.
    if target == "xtensa-esp32-none-elf"
        || target == "xtensa-esp32s3-none-elf"
        || target == "riscv32imc-unknown-none-elf"
        || target == "riscv32imafc-unknown-none-elf"
    {
        println!("cargo:rustc-link-arg=-Tlinkall.x");

        // mbedtls-rs-sys's prebuilt libs need printf/snprintf/vsnprintf. WiFi
        // builds get them from esp-wifi-sys's libprintf.a blob; ethernet-only
        // builds compile the same library (vendored mpaland/printf v4.0.0,
        // MIT) from source. `_putchar`, its output backend, is defined in
        // src/network/ethernet.rs (ethernet_p4.rs on the P4). The classic
        // ESP32 builds it with the Xtensa GCC; the ESP32-P4, which never has
        // a radio blob, with the Espressif RISC-V GCC that also compiles
        // mbedtls for it, in the hard-float ABI Rust uses for the target.
        let ethernet_only = std::env::var_os("CARGO_FEATURE_ETHERNET").is_some()
            && std::env::var_os("CARGO_FEATURE_WIFI").is_none();
        if ethernet_only && target == "xtensa-esp32-none-elf" {
            compile_printf_shim("xtensa-esp32-elf", &["-mlongcalls"]);
        }
        // The node-s31-poe (ESP32-S31) is the same case as the P4: same
        // target, wired only, never a radio blob in the link.
        if (std::env::var_os("CARGO_FEATURE_BOARD_P4_ETH").is_some()
            || std::env::var_os("CARGO_FEATURE_BOARD_S31_POE").is_some())
            && target == "riscv32imafc-unknown-none-elf"
        {
            let abi = ["-march=rv32imafc", "-mabi=ilp32f"];
            compile_printf_shim("riscv32-esp-elf", &abi);
            // strchr / strstr / puts: see the header of the file.
            compile_c_object("riscv32-esp-elf", &abi, "csrc/p4_libc.c", "p4_libc.o");
        }
    }
}

/// Compile csrc/printf.c with the `<prefix>-gcc` cross compiler espup
/// installs (on Xtensa it already serves as the linker). Linked as a bare
/// object file — archives are scanned lazily and ours would sit before the
/// mbedtls libs that need it; objects are always included, so link order
/// stops mattering.
fn compile_printf_shim(prefix: &str, arch_flags: &[&str]) {
    let gcc = format!("{prefix}-gcc");
    let objcopy = format!("{prefix}-objcopy");
    let missing = format!(
        "{gcc} not on PATH — run `. ~/export-esp.sh` (Quickstart install sets this up; the RISC-V GCC lives under ~/.espressif/tools/riscv32-esp-elf)"
    );
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is set for build scripts");
    let obj = format!("{out_dir}/printf.o");

    println!("cargo:rerun-if-changed=csrc/printf.c");
    println!("cargo:rerun-if-changed=csrc/printf.h");

    // Floats never appear in mbedtls debug output; disabling them drops the
    // soft-float double-formatting paths.
    let status = std::process::Command::new(&gcc)
        .args(arch_flags)
        .args([
            "-c",
            "-Os",
            "-ffunction-sections",
            "-DPRINTF_DISABLE_SUPPORT_FLOAT",
            "-DPRINTF_DISABLE_SUPPORT_EXPONENTIAL",
            "csrc/printf.c",
            "-o",
            &obj,
        ])
        .status()
        .unwrap_or_else(|_| panic!("{missing}"));
    assert!(status.success(), "compiling csrc/printf.c failed");

    // mpaland v4.0.0 defines printf_() etc. and aliases the standard names
    // only via header macros; mbedtls's prebuilt objects reference the
    // standard names, so rename at the symbol level.
    let status = std::process::Command::new(&objcopy)
        .args([
            "--redefine-sym=printf_=printf",
            "--redefine-sym=sprintf_=sprintf",
            "--redefine-sym=snprintf_=snprintf",
            "--redefine-sym=vsnprintf_=vsnprintf",
            "--redefine-sym=vprintf_=vprintf",
            &obj,
        ])
        .status()
        .unwrap_or_else(|_| panic!("{missing}"));
    assert!(status.success(), "renaming printf symbols failed");

    println!("cargo:rustc-link-arg={obj}");
}

/// Compile one freestanding C file with `<prefix>-gcc` and link it as a bare
/// object (same reasoning as the printf shim).
fn compile_c_object(prefix: &str, arch_flags: &[&str], src: &str, obj_name: &str) {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is set for build scripts");
    let obj = format!("{out_dir}/{obj_name}");
    let gcc = format!("{prefix}-gcc");
    println!("cargo:rerun-if-changed={src}");
    let status = std::process::Command::new(&gcc)
        .args(arch_flags)
        .args([
            "-c",
            "-Os",
            "-ffreestanding",
            "-ffunction-sections",
            src,
            "-o",
            &obj,
        ])
        .status()
        .unwrap_or_else(|_| panic!("{gcc} not on PATH — run `. ~/export-esp.sh`"));
    assert!(status.success(), "compiling {src} failed");
    println!("cargo:rustc-link-arg={obj}");
}

/// Scan src/**/*.rs for `env!("VAR")` and emit `cargo:rerun-if-env-changed` for each.
fn track_compile_env_vars() {
    use std::collections::HashSet;
    use std::path::Path;

    let mut seen = HashSet::new();
    walk_rs(Path::new("src"), &mut |contents| {
        for chunk in contents.split("env!(\"").skip(1) {
            if let Some(name) = chunk.split('"').next() {
                if seen.insert(name.to_string()) {
                    println!("cargo:rerun-if-env-changed={name}");
                }
            }
        }
    });
}

/// Recursively visit .rs files under `dir`, calling `f` with each file's contents.
fn walk_rs(dir: &std::path::Path, f: &mut dyn FnMut(&str)) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_rs(&path, f);
        } else if path.extension().is_some_and(|e| e == "rs") {
            if let Ok(contents) = std::fs::read_to_string(&path) {
                println!("cargo:rerun-if-changed={}", path.display());
                f(&contents);
            }
        }
    }
}
