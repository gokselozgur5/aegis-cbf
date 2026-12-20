#[derive(Clone, Debug, PartialEq, Eq)]
struct BuildMetadata {
    target: String,
    arithmetic: String,
}

fn metadata_ready(meta: &BuildMetadata) -> bool {
    !meta.target.is_empty() && !meta.arithmetic.is_empty()
}

#[test]
fn missing_build_metadata_blocks_a_reproducibility_claim() {
    let complete = BuildMetadata {
        target: "host".into(),
        arithmetic: "ieee754".into(),
    };
    assert!(metadata_ready(&complete));
    assert!(!metadata_ready(&BuildMetadata {
        target: String::new(),
        arithmetic: complete.arithmetic.clone(),
    }));
    assert!(!metadata_ready(&BuildMetadata {
        target: complete.target,
        arithmetic: String::new(),
    }));
}
