use std::{env, ffi::OsStr, path::PathBuf, process::Command, process::Output};

const PANIC: &str = "#[panic_handler]\nfn panic(_: &core::panic::PanicInfo<'_>) -> ! { loop {} }\n";

fn run(program: impl AsRef<OsStr>, args: &[&OsStr]) -> Output {
    let output = Command::new(program).args(args).output();
    output.expect("start the toolchain program")
}

fn checked(program: impl AsRef<OsStr>, args: &[&OsStr]) -> String {
    let output = run(program, args);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    String::from_utf8(output.stdout).expect("UTF-8 output")
}

/// Compiles `source` into a bare-metal static library in its own directory.
fn staticlib(name: &str, source: &str, extra: &[&OsStr]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&dir).expect("create the fixture directory");
    let (input, library) = (dir.join("consumer.rs"), dir.join("libconsumer.a"));
    std::fs::write(&input, format!("#![no_std]\n{PANIC}{source}")).expect("write the fixture");
    let flags = "--edition=2021 --crate-type=staticlib -Cpanic=abort -Copt-level=3 --target thumbv7em-none-eabihf -o";
    let mut args: Vec<&OsStr> = flags.split(' ').map(OsStr::new).collect();
    args.extend([library.as_os_str(), input.as_os_str()]);
    args.extend(extra);
    checked(rustc(), &args);
    library
}

fn rustc() -> std::ffi::OsString {
    env::var_os("RUSTC").unwrap_or_else(|| "rustc".into())
}

/// Links every selected part of `library` into an image next to it.
fn link(library: &std::path::Path, options: &[&str]) -> (Output, PathBuf) {
    let sysroot = checked(rustc(), &["--print".as_ref(), "sysroot".as_ref()]);
    let version = checked(rustc(), &["-vV".as_ref()]);
    let host = version.lines().find_map(|line| line.strip_prefix("host: "));
    let lld = PathBuf::from(sysroot.trim())
        .join("lib/rustlib")
        .join(host.expect("rustc host line"))
        .join("bin/rust-lld");
    let image = library.with_extension("elf");
    let mut args: Vec<&OsStr> = vec!["-flavor".as_ref(), "gnu".as_ref()];
    args.extend(options.iter().map(OsStr::new));
    args.extend([library.as_os_str(), "-o".as_ref(), image.as_os_str()]);
    (run(lld, &args), image)
}

#[test]
#[ignore = "requires the thumbv7em-none-eabihf target"]
fn an_unused_member_cannot_hide_a_host_symbol() {
    let source = r#"
        extern "C" { fn write(fd: i32, buf: *const u8, len: usize) -> isize; }
        #[no_mangle]
        pub extern "C" fn consumer_entry() -> i32 { 0 }
        #[no_mangle]
        pub unsafe extern "C" fn unused_report() { write(1, core::ptr::null(), 0); }
    "#;
    let library = staticlib("control", source, &[]);
    let entry = "--entry=consumer_entry";
    let (collected, _) = link(&library, &["--gc-sections", entry]);
    assert!(collected.status.success(), "the unused member stays hidden");
    let (whole, _) = link(&library, &[entry, "--whole-archive"]);
    let errors = String::from_utf8_lossy(&whole.stderr);
    assert!(
        !whole.status.success(),
        "the host symbol must fail the link"
    );
    assert!(errors.contains("undefined symbol: write"), "{errors}");
}

/// Lists the directories below `root` that hold Rust libraries, in any Cargo layout.
fn library_dirs(root: &std::path::Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("read the artifact directory") {
            let path = entry.expect("read a directory entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension() == Some("rlib".as_ref()) && !found.contains(&dir) {
                found.push(dir.clone());
            }
        }
    }
    found
}

#[test]
#[ignore = "requires AEGIS_ARM_ARTIFACT, LLVM_NM and the ARM target"]
fn the_target_artifact_links_without_host_symbols() {
    let artifact = env::var_os("AEGIS_ARM_ARTIFACT").expect("set AEGIS_ARM_ARTIFACT");
    let artifact = std::fs::canonicalize(artifact).expect("resolve the ARM artifact");
    let nm = env::var_os("LLVM_NM").expect("set LLVM_NM");
    let mut import = std::ffi::OsString::from("aegis_ffi=");
    import.push(&artifact);
    let mut extra = vec!["--extern".into(), import];
    let release = artifact.parent().expect("artifact directory");
    for dir in library_dirs(release) {
        let mut search = std::ffi::OsString::from("dependency=");
        search.push(dir);
        extra.extend(["-L".into(), search]);
    }
    let extra: Vec<&OsStr> = extra.iter().map(|arg| arg.as_os_str()).collect();
    let source = "pub use aegis_ffi::aegis_shield_step;\n";
    let library = staticlib("artifact", source, &extra);
    let (linked, image) = link(&library, &["--entry=aegis_shield_step", "--whole-archive"]);
    let errors = String::from_utf8_lossy(&linked.stderr);
    assert!(linked.status.success(), "{errors}");
    let symbols = checked(nm, &["--defined-only".as_ref(), image.as_os_str()]);
    let entry = symbols
        .lines()
        .any(|line| line.ends_with(" T aegis_shield_step"));
    assert!(entry, "the public entry was not retained");
}
