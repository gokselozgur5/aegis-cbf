use aegis_cli::{record::SimulationRecord, summary::summarize};

fn records<'a>(statuses: &[&'a str]) -> Vec<SimulationRecord<'a>> {
    statuses
        .iter()
        .enumerate()
        .map(|(index, &solver_status)| SimulationRecord {
            time: index as f64 * 0.125,
            margins: &[0.75],
            chosen_action: &[0.25],
            active_rows: 0,
            solver_status,
        })
        .collect()
}

#[test]
fn groups_equal_statuses_into_inclusive_sample_ranges() {
    let input = records(&["intervention", "intervention", "braking", "braking"]);
    let episodes = summarize(&input);
    let spans: Vec<_> = episodes
        .iter()
        .map(|episode| (episode.status, episode.begin_sample, episode.end_sample))
        .collect();
    assert_eq!(spans, [("intervention", 0, 1), ("braking", 2, 3)]);
}

#[test]
fn retains_single_sample_transitions_and_flushes_the_final_episode() {
    let input = records(&["intervention", "braking", "intervention"]);
    let episodes = summarize(&input);
    let spans: Vec<_> = episodes
        .iter()
        .map(|episode| (episode.status, episode.begin_sample, episode.end_sample))
        .collect();
    assert_eq!(
        spans,
        [
            ("intervention", 0, 0),
            ("braking", 1, 1),
            ("intervention", 2, 2)
        ]
    );
    assert!(summarize(&[]).is_empty());
}
