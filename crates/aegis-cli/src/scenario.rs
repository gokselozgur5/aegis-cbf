//! Strict JSON loading for offline analytic scenarios.

use serde::Deserialize;

/// Maximum size of a JSON scenario in bytes.
pub const MAX_SCENARIO_BYTES: usize = 1024 * 1024;

/// A validated scenario for offline simulation.
#[derive(Debug)]
pub struct Scenario(ScenarioData);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioData {
    initial_state: Vec<f64>,
}

impl Scenario {
    /// Returns the state at the beginning of the simulation.
    pub fn initial_state(&self) -> &[f64] {
        &self.0.initial_state
    }
}

/// Failure to load a scenario.
#[derive(Debug)]
pub enum ScenarioError {
    InputTooLarge,
    ExpectedObject,
    Json(serde_path_to_error::Error<serde_json::Error>),
    TrailingData(serde_json::Error),
}

/// Loads one scenario from a UTF-8 JSON document.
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
        serde_path_to_error::deserialize(&mut deserializer).map_err(ScenarioError::Json)?;
    deserializer.end().map_err(ScenarioError::TrailingData)?;
    Ok(Scenario(scenario))
}
