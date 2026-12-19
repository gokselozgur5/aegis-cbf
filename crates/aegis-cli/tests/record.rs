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

#[test]
fn retries_short_writes_and_reports_partial_failure() {
    use aegis_cli::record::RecordError;
    use std::io::{self, Write};

    struct ShortWriter {
        output: Vec<u8>,
        limit: usize,
    }

    impl Write for ShortWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let remaining = self.limit - self.output.len();
            if remaining == 0 {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "writer closed"));
            }
            let written = bytes.len().min(remaining).min(3);
            self.output.extend_from_slice(&bytes[..written]);
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut writer = ShortWriter {
        output: Vec::new(),
        limit: usize::MAX,
    };
    let scenario = scenario();
    write_csv(&mut writer, &scenario, &[DECISION]).unwrap();
    let expected = format!("{HEADER}0,0.5,\"[0.25, -0.0]\",0,\"optimal\"\r\n");
    assert_eq!(writer.output, expected.as_bytes());

    for limit in [0, HEADER.len() + 4] {
        writer.output.clear();
        writer.limit = limit;
        let error = write_csv(&mut writer, &scenario, &[DECISION]).unwrap_err();
        assert!(
            matches!(error, RecordError::Io(source) if source.kind() == io::ErrorKind::BrokenPipe)
        );
        assert_eq!(writer.output, &expected.as_bytes()[..limit]);
    }
}

#[test]
fn rejects_invalid_records_before_writing_any_bytes() {
    use aegis_cli::record::{RecordError, MAX_SOLVER_STATUS_BYTES};

    let scenario = scenario();
    let mut output = Vec::new();
    let mut check = |record, expected| {
        assert!(matches!(
            write_csv(&mut output, &scenario, &[DECISION, record]),
            Err(RecordError::InvalidRow { row: 1, field }) if field == expected
        ));
        assert!(output.is_empty());
    };

    let mut record = DECISION;
    record.time = f64::INFINITY;
    check(record, "time");
    record = DECISION;
    record.margins = &[0.0];
    check(record, "margins");
    record.margins = &[0.0, f64::NAN];
    check(record, "margins");
    record = DECISION;
    record.chosen_action = &[];
    check(record, "chosen_action");
    record.chosen_action = &[f64::NEG_INFINITY, 0.0];
    check(record, "chosen_action");
    record = DECISION;
    record.active_rows = 3;
    check(record, "active_rows");
    record = DECISION;
    record.solver_status = "";
    check(record, "solver_status");
    let oversized = "x".repeat(MAX_SOLVER_STATUS_BYTES + 1);
    record.solver_status = &oversized;
    check(record, "solver_status");

    assert!(matches!(
        write_csv(&mut output, &scenario, &[DECISION; 3]),
        Err(RecordError::StepBudgetExceeded { limit: 2 })
    ));
    assert!(output.is_empty());
}

#[test]
fn reports_zero_progress_and_flush_failures() {
    use aegis_cli::record::RecordError;
    use std::io::{self, Write};

    struct StalledWriter {
        accepts_bytes: bool,
    }

    impl Write for StalledWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(if self.accepts_bytes { bytes.len() } else { 0 })
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "flush failed"))
        }
    }

    let scenario = scenario();
    for (accepts_bytes, expected) in [
        (false, io::ErrorKind::WriteZero),
        (true, io::ErrorKind::BrokenPipe),
    ] {
        let writer = StalledWriter { accepts_bytes };
        let error = write_csv(writer, &scenario, &[]).unwrap_err();
        assert!(matches!(error, RecordError::Io(source) if source.kind() == expected));
    }
}
