fn uses_heap_or_std(symbol: &str) -> bool {
    // LLVM demangles Rust symbols, but legacy names may lack a Rust hash.
    let raw = symbol.strip_prefix('_').unwrap_or(symbol);
    if raw.starts_with("ZN3std") || raw.starts_with("ZN5alloc") {
        return true;
    }

    symbol
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
        .any(|path| {
            path.starts_with("std::")
                || path.starts_with("alloc::")
                || path.split("::").any(|name| {
                    matches!(
                        name,
                        "malloc"
                            | "calloc"
                            | "realloc"
                            | "free"
                            | "aligned_alloc"
                            | "posix_memalign"
                            | "_malloc_r"
                            | "_calloc_r"
                            | "_realloc_r"
                            | "_free_r"
                            | "__rust_no_alloc_shim_is_unstable"
                    ) || [
                        "__rust_alloc",
                        "__rust_dealloc",
                        "__rust_realloc",
                        "__rg_",
                        "__rdl_",
                    ]
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
                })
        })
}

#[test]
fn recognizes_heap_and_standard_library_symbols() {
    for symbol in [
        "__rustc::__rust_alloc",
        "__rustc::__rust_dealloc",
        "malloc",
        "<alloc::vec::Vec<u8> as core::ops::drop::Drop>::drop",
        "_ZN5alloc5alloc5alloc",
        "_ZN3std9panicking11begin_panic",
        "std::panicking::begin_panic",
    ] {
        assert!(uses_heap_or_std(symbol), "missed forbidden symbol {symbol}");
    }
}

#[test]
fn permits_core_and_ffi_symbols() {
    for symbol in [
        "aegis_shield_step",
        "core::alloc::layout::Layout::from_size_align",
    ] {
        assert!(!uses_heap_or_std(symbol), "rejected safe symbol {symbol}");
    }
}

#[derive(Debug, PartialEq, Eq)]
enum SymbolError<'a> {
    Empty,
    Malformed(&'a str),
    Forbidden(&'a str),
    MissingExport,
}

fn scan_symbols(output: &str) -> Result<(), SymbolError<'_>> {
    let mut seen = false;
    let mut exported = false;
    for line in output.lines().map(str::trim) {
        if line.is_empty() || line.ends_with(':') {
            continue;
        }

        let record = line.split_once(char::is_whitespace);
        let (kind, symbol) = match record {
            Some((address, rest)) if address.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
                rest.trim_start().split_once(char::is_whitespace)
            }
            _ => record,
        }
        .filter(|(kind, symbol)| kind.len() == 1 && !symbol.trim().is_empty())
        .ok_or(SymbolError::Malformed(line))?;
        let symbol = symbol.trim();
        seen = true;
        if uses_heap_or_std(symbol) {
            return Err(SymbolError::Forbidden(symbol));
        }
        exported |= kind == "T" && symbol == "aegis_shield_step";
    }
    if !seen {
        return Err(SymbolError::Empty);
    }
    if !exported {
        return Err(SymbolError::MissingExport);
    }
    Ok(())
}

#[test]
fn detects_forbidden_archive_symbols() {
    let output = concat!(
        "00000000 T aegis_shield_step\n",
        "         U malloc\n",
        "         U std::panicking::begin_panic\n",
    );
    assert_eq!(scan_symbols(output), Err(SymbolError::Forbidden("malloc")));
}

#[test]
fn detects_allocator_variants_in_symbol_records() {
    for symbol in [
        "posix_memalign",
        "_malloc_r",
        "_calloc_r",
        "_realloc_r",
        "_free_r",
        "__rustc::__rust_no_alloc_shim_is_unstable",
    ] {
        let output = format!("00000000 T aegis_shield_step\n         U {symbol}\n");
        assert_eq!(
            scan_symbols(&output),
            Err(SymbolError::Forbidden(symbol)),
            "scanning {symbol}"
        );
    }
    let output = concat!(
        "00000000 T aegis_shield_step\n",
        "00000004 T aegis_ffi::posix_memalign_status\n",
        "00000008 T aegis_ffi::_free_records\n",
    );
    assert_eq!(scan_symbols(output), Ok(()));
}

#[test]
fn requires_a_nonempty_scan_and_a_defined_global_export() {
    assert_eq!(scan_symbols("fixture.o:\n"), Err(SymbolError::Empty));
    for output in [
        "         U aegis_shield_step\n",
        "00000000 t aegis_shield_step\n",
        "00000000 T aegis_shield_step_other\n",
    ] {
        assert_eq!(scan_symbols(output), Err(SymbolError::MissingExport));
    }
    assert_eq!(
        scan_symbols("unexpected output\n"),
        Err(SymbolError::Malformed("unexpected output"))
    );
    assert_eq!(
        scan_symbols("fixture.o:\n00000000 T aegis_shield_step\n         U core::alloc::Layout\n"),
        Ok(())
    );
}

#[test]
#[ignore = "requires AEGIS_ARM_ARTIFACT and LLVM_NM"]
fn scans_arm_archive() {
    let artifact = std::env::var_os("AEGIS_ARM_ARTIFACT").expect("set AEGIS_ARM_ARTIFACT");
    let artifact = std::fs::canonicalize(&artifact)
        .unwrap_or_else(|error| panic!("resolve ARM archive {artifact:?}: {error}"));
    let nm = std::env::var_os("LLVM_NM").expect("set LLVM_NM");
    let output = std::process::Command::new(nm)
        .args(["--format=bsd", "--demangle"])
        .arg(&artifact)
        .output()
        .expect("run LLVM nm on the ARM archive");
    assert!(
        output.status.success(),
        "LLVM nm failed for {artifact:?} ({}): {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let symbols = std::str::from_utf8(&output.stdout).expect("decode LLVM nm output as UTF-8");
    assert_eq!(scan_symbols(symbols), Ok(()), "scanning {artifact:?}");
}
