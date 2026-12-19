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
                        "malloc" | "calloc" | "realloc" | "free" | "aligned_alloc"
                    ) || ["__rust_alloc", "__rust_realloc", "__rg_", "__rdl_"]
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
                })
        })
}

#[test]
fn recognizes_heap_and_standard_library_symbols() {
    for symbol in [
        "__rustc::__rust_alloc",
        "malloc",
        "<alloc::vec::Vec<u8> as core::ops::drop::Drop>::drop",
        "_ZN5alloc5alloc5alloc",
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
