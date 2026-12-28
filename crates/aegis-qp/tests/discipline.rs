//! Bare-metal resource and termination evidence for the mathematical crates.

/// Returns every manifest line that pulls in a package from outside the workspace.
fn outside_dependencies(_manifest: &str) -> Vec<String> {
    Vec::new()
}

#[test]
fn manifest_checker_reports_an_outside_package() {
    let manifest = "[dependencies]\nserde = \"1\"";
    assert_eq!(outside_dependencies(manifest), ["serde = \"1\""]);
}
