//! Policy check: one audited unsafe boundary and a fixed dependency direction.

/// Lists the workspace crates a manifest mentions outside `[package]`.
///
/// Matching names rather than keys also catches renamed and path dependencies.
fn dependencies(manifest: &str) -> Vec<&str> {
    let mut section = "";
    let mut found = Vec::new();
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.starts_with('[') {
            section = line;
        }
        if section != "[package]" {
            let words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'));
            found.extend(words.filter(|word| word.starts_with("aegis-")));
        }
    }
    found
}

/// Returns the first policy violation of one crate, naming the crate.
fn check(name: &str, lib: &str, manifest: &str) -> Result<(), String> {
    // Only the FFI crate may downgrade the ban, so that it can export symbols.
    let banned = lib.lines().map(str::trim).any(|line| {
        line == "#![forbid(unsafe_code)]"
            || (name == "aegis-ffi" && line.starts_with("#![deny(unsafe_code,"))
    });
    if !banned {
        return Err(format!("{name}: missing unsafe-code ban"));
    }
    for dependency in dependencies(manifest) {
        let allowed = match name {
            "aegis-linalg" => false,
            "aegis-qp" => dependency == "aegis-linalg",
            _ => dependency != "aegis-ffi",
        };
        if !allowed && dependency != name {
            return Err(format!("{name}: prohibited dependency on {dependency}"));
        }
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

#[test]
fn renamed_and_foreign_dependencies_are_rejected() {
    let banned = "#![forbid(unsafe_code)]\n";
    let renamed = "[dependencies]\nbridge = { package = \"aegis-ffi\", path = \"../x\" }\n";
    assert_eq!(
        check("aegis-mpc", banned, renamed),
        Err("aegis-mpc: prohibited dependency on aegis-ffi".to_string())
    );
    let table = "[dependencies.aegis-cbf]\npath = \"../aegis-cbf\"\n";
    assert_eq!(
        check("aegis-qp", banned, table),
        Err("aegis-qp: prohibited dependency on aegis-cbf".to_string())
    );
}
