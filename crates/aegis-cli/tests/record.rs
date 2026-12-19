use aegis_cli::{
    record::{write_csv, SimulationRecord},
    scenario::{load_scenario, Scenario},
};

fn scenario() -> Scenario {
    load_scenario(
        r#"{
            "state_dim": 1, "input_dim": 2, "initial_state": [0],
            "actuator_lower": [-1, -1], "actuator_upper": [1, 1],
            "braking": [-1, 0], "dt": 0.125, "steps": 2,
            "constraints": [[1], [-1]], "constraint_limits": [1, 2]
        }"#,
    )
    .unwrap()
}

const DECISION: SimulationRecord<'static> = SimulationRecord {
    time: 0.0,
    margins: &[0.75, 0.5],
    chosen_action: &[0.25, -0.0],
    active_rows: 0,
    solver_status: "optimal",
};

const HEADER: &str = "time,minimum_margin,chosen_action,active_rows,solver_status\r\n";

#[test]
fn records_exact_values_and_escapes_solver_failure() {
    let mut output = Vec::new();
    let failure = SimulationRecord {
        time: 0.125,
        margins: &[-0.25, 1.0],
        chosen_action: &[-1.0, 0.0],
        active_rows: 2,
        solver_status: "failed, \"iteration limit\"\r\nused braking",
    };
    write_csv(&mut output, &scenario(), &[DECISION, failure]).unwrap();
    let expected = [
        HEADER,
        "0,0.5,\"[0.25, -0.0]\",0,\"optimal\"\r\n",
        "0.125,-0.25,\"[-1.0, 0.0]\",2,\"failed, \"\"iteration limit\"\"\r\nused braking\"\r\n",
    ]
    .concat();
    assert_eq!(output, expected.as_bytes());
}
