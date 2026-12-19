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
