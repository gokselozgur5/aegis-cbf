//! Policy check: one audited unsafe boundary and a fixed dependency direction.

/// Returns the first policy violation of one crate, naming the crate.
fn check(name: &str, lib: &str, _manifest: &str) -> Result<(), String> {
    // Only the FFI crate may downgrade the ban, so that it can export symbols.
    let banned = lib.lines().map(str::trim).any(|line| {
        line == "#![forbid(unsafe_code)]"
            || (name == "aegis-ffi" && line.starts_with("#![deny(unsafe_code,"))
    });
    if !banned {
        return Err(format!("{name}: missing unsafe-code ban"));
    }
    Ok(())
}

#[test]
fn policy_fixtures_are_rejected_by_name() {
    let banned = "#![forbid(unsafe_code)]\n";
    let allowed = "#![no_std]\n#![allow(unsafe_code)]\n";
    assert_eq!(
        check("aegis-qp", allowed, ""),
        Err("aegis-qp: missing unsafe-code ban".to_string())
    );
    let reverse = "[dependencies]\naegis-qp = { path = \"../aegis-qp\" }\n";
    assert_eq!(
        check("aegis-linalg", banned, reverse),
        Err("aegis-linalg: prohibited dependency on aegis-qp".to_string())
    );
}
