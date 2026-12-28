//! Bare-metal resource and termination evidence for the mathematical crates.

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
