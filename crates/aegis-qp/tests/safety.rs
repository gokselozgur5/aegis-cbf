//! Policy check: one audited unsafe boundary and a fixed dependency direction.

use std::{ffi::OsString, fs, path::Path};

/// Cuts a line at the first `#` that is not inside a quoted string.
fn uncommented(line: &str) -> &str {
    let mut quote = None;
    let mut escaped = false;
    let end = line.find(|c: char| {
        if escaped {
            escaped = false;
            return false;
        }
        match quote {
            Some('"') if c == '\\' => escaped = true,
            Some(open) if c == open => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            _ => {}
        }
        quote.is_none() && c == '#'
    });
    &line[..end.unwrap_or(line.len())]
}

/// Lists the workspace crates a manifest mentions outside `[package]`.
///
/// Matching names rather than keys also catches renamed and path dependencies.
fn dependencies(manifest: &str) -> Vec<&str> {
    let mut section = "";
    let mut found = Vec::new();
    for line in manifest.lines() {
        let line = uncommented(line).trim();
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

/// Returns the crate that the root manifest renames for its members.
///
/// Only an assigned `package` key renames; `package.repository` and similar tables do not.
fn renamed_in_workspace(root: &str) -> Option<&str> {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    root.lines().find_map(|line| {
        let line = uncommented(line);
        line.match_indices("package").find_map(|(at, key)| {
            if line[..at].ends_with(part) {
                return None;
            }
            let value = line[at + key.len()..]
                .trim_start_matches(['"', '\'', ' ', '\t'])
                .strip_prefix('=')?;
            let value = value.trim_start();
            let name = value.trim_start_matches(['"', '\'']);
            if name.len() == value.len() {
                return None;
            }
            name.split(['"', '\''])
                .next()
                .filter(|name| name.starts_with("aegis-"))
        })
    })
}

/// Returns the first line with TOML syntax that the line scanners do not read.
fn unsupported(manifest: &str) -> Option<&str> {
    let marks = ["\"\"\"", "'''", "\\"];
    let mut lines = manifest.lines();
    lines.find(|line| marks.iter().any(|mark| line.contains(mark)))
}

/// Returns the first policy violation of one crate, naming the crate.
fn check(name: &str, lib: &str, manifest: &str) -> Result<(), String> {
    // Only the FFI crate may downgrade the ban, so that it can export symbols.
    let mut header = lib
        .lines()
        .map(str::trim)
        .take_while(|line| line.is_empty() || line.starts_with("//") || line.starts_with("#!["));
    let banned = header.any(|line| {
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

/// Lists the sorted names of the crates below a directory.
fn crate_names(directory: &Path) -> Vec<OsString> {
    let mut names: Vec<_> = fs::read_dir(directory)
        .expect("crates directory")
        .map(|entry| entry.expect("crate entry"))
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| entry.file_name())
        .collect();
    names.sort();
    names
}

#[test]
fn non_crate_entries_are_ignored() {
    let root = std::env::temp_dir().join(format!("aegis-policy-{}", std::process::id()));
    fs::create_dir_all(root.join("stray")).expect("stray directory");
    fs::create_dir_all(root.join("aegis-new")).expect("crate directory");
    fs::write(root.join(".DS_Store"), "").expect("stray file");
    fs::write(root.join("aegis-new/Cargo.toml"), "").expect("manifest");
    let found = crate_names(&root);
    fs::remove_dir_all(&root).expect("cleanup");
    assert_eq!(found, ["aegis-new"]);
}

#[test]
fn policy_fixtures_are_rejected_by_name() {
    let banned = "#![forbid(unsafe_code)]\n";
    let allowed = "#![no_std]\n#![allow(unsafe_code)]\n";
    assert_eq!(
        check("aegis-qp", allowed, ""),
        Err("aegis-qp: missing unsafe-code ban".to_string())
    );
    let commented = "/*\n#![forbid(unsafe_code)]\n*/\n";
    assert_eq!(
        check("aegis-qp", commented, ""),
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
    let hash = "[dependencies]\nbridge = { path = \"a#b\", package = \"aegis-ffi\" }\n";
    assert_eq!(
        check("aegis-mpc", banned, hash),
        Err("aegis-mpc: prohibited dependency on aegis-ffi".to_string())
    );
}

#[test]
fn workspace_renames_are_detected() {
    let inline = "[workspace.dependencies]\nbridge = { package = \"aegis-ffi\" }\n";
    assert_eq!(renamed_in_workspace(inline), Some("aegis-ffi"));
    let table = "[workspace.dependencies.bridge]\npackage = \"aegis-ffi\"\n";
    assert_eq!(renamed_in_workspace(table), Some("aegis-ffi"));
    let plain = "[workspace.dependencies]\naegis-ffi = { path = \"crates/aegis-ffi\" }\n";
    assert_eq!(renamed_in_workspace(plain), None);
    let dotted = "[workspace]\ndependencies.bridge = { package = \"aegis-ffi\" }\n";
    assert_eq!(renamed_in_workspace(dotted), Some("aegis-ffi"));
    let spaced = "[ workspace.dependencies ]\nbridge = { package = \"aegis-ffi\" }\n";
    assert_eq!(renamed_in_workspace(spaced), Some("aegis-ffi"));
    let metadata = "[workspace]\npackage.repository = \"https://example.com/aegis-cbf\"\n";
    assert_eq!(renamed_in_workspace(metadata), None);
    let profile = "[profile.release]\npackage.aegis-qp.opt-level = 3\n";
    assert_eq!(renamed_in_workspace(profile), None);
    let quoted = "[workspace.dependencies.bridge]\n\"package\" = \"aegis-ffi\" # alias\n";
    assert_eq!(renamed_in_workspace(quoted), Some("aegis-ffi"));
    let suffixed = "[workspace.metadata]\nold-package = \"aegis-ffi\"\n";
    assert_eq!(renamed_in_workspace(suffixed), None);
    let hash = "[workspace.dependencies]\nbridge = { path = \"a#b\", package = \"aegis-ffi\" }\n";
    assert_eq!(renamed_in_workspace(hash), Some("aegis-ffi"));
    let comment = "x = 1 # package = \"aegis-ffi\"";
    assert_eq!(renamed_in_workspace(comment), None);
    let foreign = "[workspace.dependencies]\ns = { package = \"serde\", path = \"../aegis-x\" }\n";
    assert_eq!(renamed_in_workspace(foreign), None);
    let metadata = "[workspace]\npackage = { repository = \"https://example.com/aegis-cbf\" }\n";
    assert_eq!(renamed_in_workspace(metadata), None);
    let profile = "[profile.release]\npackage = { aegis-qp = { opt-level = 3 } }\n";
    assert_eq!(renamed_in_workspace(profile), None);
    let escaped = "b = { path = \"a\\\"#b\", package = \"aegis-ffi\" }";
    assert_eq!(renamed_in_workspace(escaped), Some("aegis-ffi"));
    let closed = "x = \"\\\"\" # package = \"aegis-ffi\"";
    assert_eq!(renamed_in_workspace(closed), None);
    let literal = "b = { path = 'a\\', package = \"aegis-ffi\" } # c";
    assert_eq!(renamed_in_workspace(literal), Some("aegis-ffi"));
    let triple = "[workspace.dependencies.bridge]\npackage = \"\"\"aegis-ffi\"\"\"\n";
    assert_eq!(renamed_in_workspace(triple), Some("aegis-ffi"));
}

#[test]
fn unsupported_manifest_syntax_is_detected() {
    let basic = "b = { path = \"\"\"a\"#b\"\"\", package = \"aegis-ffi\" }";
    assert_eq!(unsupported(basic), Some(basic));
    let literal = "b = { path = '''a'#b''', package = \"aegis-ffi\" }";
    assert_eq!(unsupported(literal), Some(literal));
    let unicode = "package = \"aegis\\u002Dffi\"";
    assert_eq!(unsupported(unicode), Some(unicode));
    let plain = "b = { path = \"a#b\", package = \"\" }";
    assert_eq!(unsupported(plain), None);
}

#[test]
fn real_crate_roots_respect_the_policy() {
    const CRATES: [&str; 10] = [
        "aegis-cbf",
        "aegis-cli",
        "aegis-envelopes",
        "aegis-ffi",
        "aegis-geom",
        "aegis-guard",
        "aegis-linalg",
        "aegis-mpc",
        "aegis-qp",
        "aegis-viz",
    ];
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // A crate added without a policy entry must fail here.
    assert_eq!(crate_names(&crates), CRATES);
    let root = fs::read_to_string(crates.join("../Cargo.toml")).expect("root manifest");
    assert_eq!(unsupported(&root), None, "root manifest");
    assert_eq!(renamed_in_workspace(&root), None, "renamed workspace crate");
    for name in CRATES {
        let read = |file: &str| fs::read_to_string(crates.join(name).join(file)).expect(name);
        assert_eq!(unsupported(&read("Cargo.toml")), None, "{name}");
        let result = check(name, &read("src/lib.rs"), &read("Cargo.toml"));
        assert_eq!(result, Ok(()), "policy violation in {name}");
    }
}
