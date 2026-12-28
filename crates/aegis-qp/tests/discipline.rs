//! Bare-metal resource and termination evidence for the mathematical crates.

use std::{fs, path::Path};

const MATH_CRATES: [&str; 7] = [
    "aegis-linalg",
    "aegis-qp",
    "aegis-cbf",
    "aegis-mpc",
    "aegis-geom",
    "aegis-envelopes",
    "aegis-ffi",
];
/// Returns every manifest line that pulls in a package from outside the workspace.
fn outside_dependencies(manifest: &str) -> Vec<String> {
    let is_linked = |name: &str| name == "dependencies" || name == "build-dependencies";
    let mut linked = false;
    let mut offending = Vec::new();
    for line in manifest.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            let header = header.split(']').next().unwrap_or(header);
            let mut parts = header.split('.').rev();
            linked = parts.next().is_some_and(is_linked);
            // A `[dependencies.name]` table could hide its source on a later line.
            if parts.next().is_some_and(is_linked) {
                offending.push(line.to_string());
            }
        } else if linked && !line.contains("path = \"../aegis-") {
            offending.push(line.to_string());
        }
    }
    offending
}

#[test]
fn manifest_checker_reports_an_outside_package() {
    let manifest = "[dependencies]\nserde = \"1\"";
    assert_eq!(outside_dependencies(manifest), ["serde = \"1\""]);
}

fn assert_no_heap_imports(name: &str, directory: &Path) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_no_heap_imports(name, &path);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            for line in fs::read_to_string(&path).unwrap().lines() {
                let banned = ["extern crate alloc", "extern crate std"];
                let found = banned.iter().any(|import| line.contains(import));
                assert!(!found, "{name}: {}: {line}", path.display());
            }
        }
    }
}

#[test]
fn math_crates_stay_self_contained_without_a_heap() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for name in MATH_CRATES {
        let root = crates.join(name);
        let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let offending = outside_dependencies(&manifest);
        assert!(offending.is_empty(), "{name}: {}", offending[0]);
        let library = fs::read_to_string(root.join("src/lib.rs")).unwrap();
        let no_std = library.lines().any(|line| line.trim() == "#![no_std]");
        assert!(no_std, "{name}: src/lib.rs lacks #![no_std]");
        assert_no_heap_imports(name, &root.join("src"));
    }
}
