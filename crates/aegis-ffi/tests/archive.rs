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
    staticlib("control", source, &[]);
}
