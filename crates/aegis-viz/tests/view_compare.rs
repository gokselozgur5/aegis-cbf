use aegis_viz::{compare_snapshots, CompareError, HalfSpace, RowState, Snapshot};
use RowState::{Absent, Active, Inactive};

fn row(axis: usize, sign: f64, offset: f64) -> HalfSpace {
    let mut normal = [0.0; 3];
    normal[axis] = sign;
    HalfSpace { normal, offset }
}

// Ids 1 to 6 are the cube [-1, 1]^3, id 7 and above bound x from above.
fn rows(extra: &[f64]) -> Vec<HalfSpace> {
    let cube = (0..6).map(|i| row(i / 2, if i % 2 == 0 { 1.0 } else { -1.0 }, 1.0));
    cube.chain(extra.iter().map(|&x| row(0, 1.0, x))).collect()
}

fn snap<'a>(row_ids: &'a [u32], rows: &'a [HalfSpace]) -> Snapshot<'a> {
    Snapshot { row_ids, rows }
}

#[test]
fn moved_and_removed_rows_are_matched_by_id() {
    let (previous, mut current) = (rows(&[0.5, 0.75]), rows(&[2.0]));
    current.rotate_right(1);
    let out = compare_snapshots(
        snap(&[1, 2, 3, 4, 5, 6, 7, 8], &previous),
        snap(&[7, 1, 2, 3, 4, 5, 6], &current),
    )
    .unwrap();
    for (volume, largest) in [(&out.previous, 0.5), (&out.current, 1.0)] {
        let max = volume
            .vertices
            .iter()
            .map(|v| v[0])
            .fold(f64::MIN, f64::max);
        assert_eq!(max, largest);
    }
    let legend: Vec<_> = out
        .legend
        .iter()
        .map(|e| (e.row_id, e.previous, e.current))
        .collect();
    assert_eq!(legend[0], (1, Inactive, Active));
    assert_eq!(legend[6..], [(7, Active, Inactive), (8, Inactive, Absent)]);
}
