use aegis_cli::scenario::{load_scenario, ScenarioError};

fn scenario(dt: &str, duration: &str) -> String {
    format!(
        r#"{{
            "state_dim": 1, "input_dim": 1, "initial_state": [0.0],
            "actuator_lower": [-1.0], "actuator_upper": [1.0], "braking": [0.0],
            "constraints": [[1.0]], "constraint_limits": [1.0],
            "dt": {dt}, {duration}
        }}"#
    )
}

#[test]
fn loads_exact_horizons_and_existing_step_counts() {
    for duration in [r#""horizon": 0.375"#, r#""steps": 3"#] {
        let loaded = load_scenario(&scenario("0.125", duration)).unwrap();
        assert_eq!(loaded.time_settings(), (0.125, 3));
    }
}

#[test]
fn identifies_invalid_grid_fields() {
    for (dt, duration, expected) in [
        ("0.125", r#""horizon": 0"#, "horizon"),
        ("0.125", r#""horizon": 125000.125"#, "horizon"),
        ("0.125", r#""horizon": 0.4"#, "horizon"),
        ("0.1", r#""horizon": 1"#, "horizon"),
        ("0.125", r#""horizon": 1e999"#, "horizon"),
        ("0.125", r#""horizon": null"#, "horizon"),
        ("0.125", r#""steps": 3, "horizon": 0.375"#, "horizon"),
        ("0", r#""horizon": 0.375"#, "dt"),
    ] {
        let error = load_scenario(&scenario(dt, duration)).unwrap_err();
        let actual = match &error {
            ScenarioError::InvalidField { field, .. } => field,
            ScenarioError::Json(error) => error.path(),
            other => panic!("expected a field error, got {other}"),
        };
        assert_eq!(actual, expected, "{error}");
    }
}
