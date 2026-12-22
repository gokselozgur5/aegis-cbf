//! Strict JSON loading for offline analytic scenarios.

use serde::Deserialize;
use std::{error::Error, fmt};

/// Maximum size of a JSON scenario in bytes.
pub const MAX_SCENARIO_BYTES: usize = 1024 * 1024;

/// Maximum number of state or actuator components.
pub const MAX_DIMENSION: usize = 64;

/// Maximum number of fixed simulation steps.
pub const MAX_STEPS: usize = 1_000_000;

/// Maximum number of linear state constraints.
pub const MAX_CONSTRAINTS: usize = 256;

/// A validated scenario for offline simulation.
#[derive(Debug)]
pub struct Scenario(ScenarioData, usize);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioData {
    state_dim: usize,
    input_dim: usize,
    initial_state: Vec<f64>,
    actuator_lower: Vec<f64>,
    actuator_upper: Vec<f64>,
    braking: Vec<f64>,
    dt: f64,
    #[serde(default, deserialize_with = "present")]
    steps: Option<usize>,
    #[serde(default, deserialize_with = "present")]
    horizon: Option<f64>,
    #[serde(default)]
    constraints: Vec<Vec<f64>>,
    #[serde(default)]
    constraint_limits: Vec<f64>,
}

impl Scenario {
    /// Returns the number of state components.
    pub fn state_dim(&self) -> usize {
        self.0.state_dim
    }

    /// Returns the number of actuator components.
    pub fn input_dim(&self) -> usize {
        self.0.input_dim
    }

    /// Returns the inclusive lower and upper actuator limits.
    pub fn actuator_bounds(&self) -> (&[f64], &[f64]) {
        (&self.0.actuator_lower, &self.0.actuator_upper)
    }

    /// Returns the fallback actuator command.
    pub fn braking(&self) -> &[f64] {
        &self.0.braking
    }

    /// Returns the fixed timestep and the number of steps.
    pub fn time_settings(&self) -> (f64, usize) {
        (self.0.dt, self.1)
    }

    /// Returns the rows and upper limits of `constraints * state <= constraint_limits`.
    pub fn constraints(&self) -> (&[Vec<f64>], &[f64]) {
        (&self.0.constraints, &self.0.constraint_limits)
    }

    /// Returns the state at the beginning of the simulation.
    pub fn initial_state(&self) -> &[f64] {
        &self.0.initial_state
    }
}

/// A JSON deserialization failure with its location in the scenario.
#[derive(Debug)]
pub struct ScenarioJsonError {
    path: String,
    source: serde_json::Error,
}

impl ScenarioJsonError {
    /// Returns the JSON path reported during deserialization.
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for ScenarioJsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path == "." {
            return fmt::Display::fmt(&self.source, f);
        }
        write!(f, "{}: {}", self.path, self.source)
    }
}

impl Error for ScenarioJsonError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

/// Failure to load a scenario.
#[derive(Debug)]
pub enum ScenarioError {
    InputTooLarge,
    ExpectedObject,
    Json(ScenarioJsonError),
    TrailingData(serde_json::Error),
    InvalidField { field: String, reason: FieldError },
}

impl fmt::Display for ScenarioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge => write!(f, "scenario exceeds {MAX_SCENARIO_BYTES} bytes"),
            Self::ExpectedObject => f.write_str("expected a JSON object"),
            Self::Json(error) => write!(f, "invalid scenario JSON: {error}"),
            Self::TrailingData(error) => write!(f, "unexpected data after scenario: {error}"),
            Self::InvalidField { field, reason } => write!(f, "{field}: {reason}"),
        }
    }
}

impl Error for ScenarioError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Json(error) => error.source(),
            Self::TrailingData(error) => Some(error),
            _ => None,
        }
    }
}

/// The reason a scenario field was rejected.
#[derive(Debug, PartialEq, Eq)]
pub enum FieldError {
    DimensionOutOfRange,
    InvertedBounds,
    OutsideActuatorBounds,
    InvalidTimestep,
    StepCountOutOfRange,
    NonFiniteHorizon,
    InvalidHorizon,
    ExpectedSingleDuration,
    MissingConstraints,
    TooManyConstraints,
    ZeroConstraintRow,
    UnrepresentableProjection,
    InitialStateOutsideConstraint,
    Length { expected: usize, actual: usize },
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionOutOfRange => write!(f, "expected a dimension in 1..={MAX_DIMENSION}"),
            Self::Length { expected, actual } => {
                write!(f, "expected {expected} entries, found {actual}")
            }
            Self::InvertedBounds => f.write_str("upper bound is below lower bound"),
            Self::OutsideActuatorBounds => {
                f.write_str("braking command is outside actuator bounds")
            }
            Self::InvalidTimestep => f.write_str("expected a finite positive timestep"),
            Self::StepCountOutOfRange => write!(f, "expected a step count in 1..={MAX_STEPS}"),
            Self::NonFiniteHorizon => f.write_str("simulation duration exceeds finite range"),
            Self::InvalidHorizon => {
                write!(f, "expected an exact horizon of 1..={MAX_STEPS} timesteps")
            }
            Self::ExpectedSingleDuration => f.write_str("provide exactly one of steps and horizon"),
            Self::MissingConstraints => f.write_str("expected at least one constraint"),
            Self::TooManyConstraints => write!(f, "expected at most {MAX_CONSTRAINTS} constraints"),
            Self::ZeroConstraintRow => f.write_str("expected a nonzero constraint row"),
            Self::UnrepresentableProjection => {
                f.write_str("initial state projection overflowed or underflowed")
            }
            Self::InitialStateOutsideConstraint => {
                f.write_str("initial state is outside the constraint")
            }
        }
    }
}

fn invalid(field: impl Into<String>, reason: FieldError) -> ScenarioError {
    ScenarioError::InvalidField {
        field: field.into(),
        reason,
    }
}

fn check_length(field: &str, expected: usize, actual: usize) -> Result<(), ScenarioError> {
    if expected != actual {
        return Err(invalid(field, FieldError::Length { expected, actual }));
    }
    Ok(())
}

fn check_constraints(scenario: &ScenarioData) -> Result<(), ScenarioError> {
    let count = scenario.constraints.len();
    if count == 0 {
        return Err(invalid("constraints", FieldError::MissingConstraints));
    }
    if count > MAX_CONSTRAINTS {
        return Err(invalid("constraints", FieldError::TooManyConstraints));
    }
    check_length("constraint_limits", count, scenario.constraint_limits.len())?;
    for (index, (row, &limit)) in scenario
        .constraints
        .iter()
        .zip(&scenario.constraint_limits)
        .enumerate()
    {
        if row.len() != scenario.state_dim {
            return Err(invalid(
                format!("constraints[{index}]"),
                FieldError::Length {
                    expected: scenario.state_dim,
                    actual: row.len(),
                },
            ));
        }
        check_initial_projection(scenario, index, row, limit)?;
    }
    Ok(())
}

fn check_initial_projection(
    scenario: &ScenarioData,
    index: usize,
    row: &[f64],
    limit: f64,
) -> Result<(), ScenarioError> {
    let field = || format!("constraints[{index}]");
    if row.iter().all(|&coefficient| coefficient == 0.0) {
        return Err(invalid(field(), FieldError::ZeroConstraintRow));
    }

    let mut projection = 0.0;
    for (&coefficient, &state) in row.iter().zip(&scenario.initial_state) {
        let term = coefficient * state;
        projection += term;
        if !projection.is_finite() || (term == 0.0 && coefficient != 0.0 && state != 0.0) {
            return Err(invalid(field(), FieldError::UnrepresentableProjection));
        }
    }
    if projection > limit {
        return Err(invalid(field(), FieldError::InitialStateOutsideConstraint));
    }
    Ok(())
}

fn check_timestep(dt: f64) -> Result<(), ScenarioError> {
    if !dt.is_finite() || dt <= 0.0 {
        return Err(invalid("dt", FieldError::InvalidTimestep));
    }
    Ok(())
}

fn check_steps(dt: f64, steps: usize) -> Result<(), ScenarioError> {
    if !(1..=MAX_STEPS).contains(&steps) {
        return Err(invalid("steps", FieldError::StepCountOutOfRange));
    }
    if !(dt * steps as f64).is_finite() {
        return Err(invalid("dt", FieldError::NonFiniteHorizon));
    }
    Ok(())
}

fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

fn resolve_steps(scenario: &ScenarioData) -> Result<usize, ScenarioError> {
    let dt = scenario.dt;
    check_timestep(dt)?;
    match (scenario.steps, scenario.horizon) {
        (Some(steps), None) => check_steps(dt, steps).map(|()| steps),
        (None, Some(horizon)) => {
            let steps = horizon / dt;
            if !(1.0..=MAX_STEPS as f64).contains(&steps) || horizon % dt != 0.0 {
                return Err(invalid("horizon", FieldError::InvalidHorizon));
            }
            Ok(steps as usize)
        }
        (Some(_), Some(_)) => Err(invalid("horizon", FieldError::ExpectedSingleDuration)),
        (None, None) => Err(invalid("steps", FieldError::ExpectedSingleDuration)),
    }
}

/// Loads one scenario from a UTF-8 JSON document.
///
/// Provide `dt` with either `steps` or `horizon`. The parsed `f64` horizon
/// must be an exact positive integer multiple of the parsed timestep.
pub fn load_scenario(json: &str) -> Result<Scenario, ScenarioError> {
    if json.len() > MAX_SCENARIO_BYTES {
        return Err(ScenarioError::InputTooLarge);
    }
    if !json
        .trim_start_matches([' ', '\t', '\n', '\r'])
        .starts_with('{')
    {
        return Err(ScenarioError::ExpectedObject);
    }

    let mut deserializer = serde_json::Deserializer::from_str(json);
    let scenario: ScenarioData =
        serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
            ScenarioError::Json(ScenarioJsonError {
                path: error.path().to_string(),
                source: error.into_inner(),
            })
        })?;
    deserializer.end().map_err(ScenarioError::TrailingData)?;
    for (field, size) in [
        ("state_dim", scenario.state_dim),
        ("input_dim", scenario.input_dim),
    ] {
        if !(1..=MAX_DIMENSION).contains(&size) {
            return Err(invalid(field, FieldError::DimensionOutOfRange));
        }
    }
    check_length(
        "initial_state",
        scenario.state_dim,
        scenario.initial_state.len(),
    )?;
    check_length(
        "actuator_lower",
        scenario.input_dim,
        scenario.actuator_lower.len(),
    )?;
    check_length(
        "actuator_upper",
        scenario.input_dim,
        scenario.actuator_upper.len(),
    )?;
    for (axis, (&lower, &upper)) in scenario
        .actuator_lower
        .iter()
        .zip(&scenario.actuator_upper)
        .enumerate()
    {
        if lower > upper {
            return Err(invalid(
                format!("actuator_upper[{axis}]"),
                FieldError::InvertedBounds,
            ));
        }
    }
    check_length("braking", scenario.input_dim, scenario.braking.len())?;
    for (axis, ((&lower, &upper), &braking)) in scenario
        .actuator_lower
        .iter()
        .zip(&scenario.actuator_upper)
        .zip(&scenario.braking)
        .enumerate()
    {
        if !(lower..=upper).contains(&braking) {
            return Err(invalid(
                format!("braking[{axis}]"),
                FieldError::OutsideActuatorBounds,
            ));
        }
    }
    let steps = resolve_steps(&scenario)?;
    check_constraints(&scenario)?;
    Ok(Scenario(scenario, steps))
}
