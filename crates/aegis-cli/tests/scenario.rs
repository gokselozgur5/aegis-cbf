use aegis_cli::scenario::{load_scenario, FieldError, ScenarioError};

const VALID: &str = r#"{
    "state_dim": 2,
    "input_dim": 1,
    "initial_state": [1.0, 0.0],
    "actuator_lower": [-1.0],
    "actuator_upper": [0.0],
    "braking": [-1.0],
    "dt": 0.125,
    "steps": 8,
    "constraints": [[1.0, 0.0]],
    "constraint_limits": [1.0]
}"#;

fn assert_invalid(json: &str, expected_field: &str, expected_reason: FieldError) {
    match load_scenario(json).unwrap_err() {
        ScenarioError::InvalidField { field, reason } => {
            assert_eq!(field, expected_field);
            assert_eq!(reason, expected_reason);
        }
        other => panic!("expected a field error, got {other}"),
    }
}

#[test]
fn loads_a_scenario_on_inclusive_boundaries() {
    let scenario = load_scenario(VALID).unwrap();
    assert_eq!((scenario.state_dim(), scenario.input_dim()), (2, 1));
    assert_eq!(scenario.initial_state(), &[1.0, 0.0]);
    assert_eq!(scenario.braking(), &[-1.0]);
    assert_eq!(scenario.time_settings(), (0.125, 8));
}

#[test]
fn identifies_missing_constraints_and_inconsistent_dimensions() {
    let missing = VALID.replace(r#""constraints": [[1.0, 0.0]],"#, "");
    assert_invalid(&missing, "constraints", FieldError::MissingConstraints);
    let inconsistent = VALID.replace(r#""state_dim": 2"#, r#""state_dim": 3"#);
    assert_invalid(
        &inconsistent,
        "initial_state",
        FieldError::Length {
            expected: 3,
            actual: 2,
        },
    );
}

#[test]
fn rejects_malformed_or_nonfinite_numbers_at_their_json_path() {
    for number in ["NaN", "1e999", "null"] {
        let json = VALID.replace("[1.0, 0.0]", &format!("[{number}, 0.0]"));
        let ScenarioError::Json(error) = load_scenario(&json).unwrap_err() else {
            panic!("expected a JSON error for {number}");
        };
        assert_eq!(error.path().to_string(), "initial_state[0]");
    }
}

#[test]
fn reports_the_nested_path_and_json_source_for_a_malformed_number() {
    let json = VALID.replace("[[1.0, 0.0]]", "[[1.0, 1e+]]");
    let error = load_scenario(&json).unwrap_err();
    let source = std::error::Error::source(&error)
        .and_then(|source| source.downcast_ref::<serde_json::Error>())
        .expect("expected the original JSON parser error");
    assert!(source.is_syntax());
    assert_eq!(
        error.to_string(),
        format!("invalid scenario JSON: constraints[0][1]: {source}")
    );
}

#[test]
fn rejects_unknown_and_duplicate_fields() {
    for extra in [r#""unknown": 2,"#, r#""state_dim": 2,"#] {
        let json = VALID.replacen('{', &format!("{{{extra}"), 1);
        assert!(matches!(load_scenario(&json), Err(ScenarioError::Json(_))));
    }
}

#[test]
fn rejects_wrong_root_trailing_data_and_oversized_documents() {
    assert!(matches!(
        load_scenario("[]"),
        Err(ScenarioError::ExpectedObject)
    ));
    assert!(matches!(
        load_scenario(&format!("{VALID} {{}}")),
        Err(ScenarioError::TrailingData(_))
    ));
    let oversized = " ".repeat(aegis_cli::scenario::MAX_SCENARIO_BYTES + 1);
    assert!(matches!(
        load_scenario(&oversized),
        Err(ScenarioError::InputTooLarge)
    ));
}

#[test]
fn rejects_invalid_actuator_and_time_settings() {
    for (original, replacement, field, reason) in [
        (
            r#""actuator_upper": [0.0]"#,
            r#""actuator_upper": [-2.0]"#,
            "actuator_upper[0]",
            FieldError::InvertedBounds,
        ),
        (
            r#""braking": [-1.0]"#,
            r#""braking": [-2.0]"#,
            "braking[0]",
            FieldError::OutsideActuatorBounds,
        ),
        (
            r#""dt": 0.125"#,
            r#""dt": 0"#,
            "dt",
            FieldError::InvalidTimestep,
        ),
        (
            r#""steps": 8"#,
            r#""steps": 1000001"#,
            "steps",
            FieldError::StepCountOutOfRange,
        ),
        (
            r#""dt": 0.125"#,
            r#""dt": 1e308"#,
            "dt",
            FieldError::NonFiniteHorizon,
        ),
    ] {
        assert_invalid(&VALID.replace(original, replacement), field, reason);
    }
}

#[test]
fn rejects_inconsistent_or_invalid_keep_in_constraints() {
    for (row, state, reason) in [
        (
            "[1.0]",
            "[1.0, 0.0]",
            FieldError::Length {
                expected: 2,
                actual: 1,
            },
        ),
        ("[0, 0]", "[1.0, 0.0]", FieldError::ZeroConstraintRow),
        (
            "[2, 0]",
            "[1.0, 0.0]",
            FieldError::InitialStateOutsideConstraint,
        ),
        (
            "[1e308, 0]",
            "[2.0, 0.0]",
            FieldError::UnrepresentableProjection,
        ),
    ] {
        let json = VALID
            .replacen("[1.0, 0.0]", state, 1)
            .replace("[[1.0, 0.0]]", &format!("[{row}]"));
        assert_invalid(&json, "constraints[0]", reason);
    }
}
