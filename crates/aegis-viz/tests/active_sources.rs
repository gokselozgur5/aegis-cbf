use aegis_viz::{clip_halfspaces, ClippedVolume, HalfSpace, Selection};

// Rows are -x, +x, -y, +y, -z, +z of the unit cube.
const IDS: [u32; 6] = [70, 10, 20, 30, 40, 50];

fn cube_rows() -> Vec<HalfSpace> {
    let row = |index: usize| {
        let mut normal = [0.0; 3];
        normal[index / 2] = if index & 1 == 0 { -1.0 } else { 1.0 };
        let offset = (index % 2) as f64;
        HalfSpace { normal, offset }
    };
    (0..6).map(row).collect()
}

fn face_of(volume: &ClippedVolume, row: usize) -> usize {
    let found = volume.faces.iter().position(|f| f.halfspace_index == row);
    found.expect("row bounds a face")
}

#[test]
fn adjacent_faces_report_their_own_row_ids() {
    let volume = clip_halfspaces(&cube_rows()).unwrap();
    let x = Selection::select(&volume, &IDS, face_of(&volume, 1)).unwrap();
    let y = Selection::select(&volume, &IDS, face_of(&volume, 3)).unwrap();
    assert_eq!((x.row_id(), y.row_id()), (10, 30));
}

#[test]
fn selection_follows_its_row_until_the_face_disappears() {
    let mut rows = cube_rows();
    let volume = clip_halfspaces(&rows).unwrap();
    let selected = Selection::select(&volume, &IDS, face_of(&volume, 1)).unwrap();

    let order = [4, 3, 0, 5, 2, 1];
    let shuffled: Vec<_> = order.iter().map(|&i| rows[i]).collect();
    let ids: Vec<_> = order.iter().map(|&i| IDS[i]).collect();
    let reordered = clip_halfspaces(&shuffled).unwrap();
    assert_eq!(selected.refresh(&reordered, &ids), Some(selected));

    // A seventh row keeps the cube closed while row 10 moves outside it.
    rows.push(rows[1]);
    rows[1].offset = 2.0;
    let ids = [70, 10, 20, 30, 40, 50, 60];
    let replaced = clip_halfspaces(&rows).unwrap();
    assert!(replaced.faces.iter().all(|f| f.halfspace_index != 1));
    assert_eq!(selected.refresh(&replaced, &ids), None);
}

#[test]
fn face_position_is_not_the_row_index() {
    let mut rows = cube_rows();
    rows.insert(0, rows[1]);
    rows[0].offset = 2.0;
    let ids = [60, 70, 10, 20, 30, 40, 50];
    let volume = clip_halfspaces(&rows).unwrap();
    let selected = Selection::select(&volume, &ids, 1).unwrap();
    assert_eq!(volume.faces[1].halfspace_index, 2);
    assert_eq!(selected.row_id(), 10);
}

#[test]
fn mismatched_ids_and_missing_faces_select_nothing() {
    let volume = clip_halfspaces(&cube_rows()).unwrap();
    let selected = Selection::select(&volume, &IDS, 0).unwrap();
    assert_eq!(Selection::select(&volume, &IDS[..5], 0), None);
    assert_eq!(selected.refresh(&volume, &IDS[..5]), None);
    assert_eq!(Selection::select(&volume, &[1; 7], 0), None);
    assert_eq!(Selection::select(&volume, &IDS, 6), None);
}

#[test]
fn repeated_row_ids_select_nothing() {
    let volume = clip_halfspaces(&cube_rows()).unwrap();
    let repeated = [70, 10, 20, 10, 40, 50];
    let pick = |ids: &[u32], row| Selection::select(&volume, ids, face_of(&volume, row));
    assert_eq!(pick(&repeated, 1), None);
    assert_eq!(pick(&repeated, 0).map(|s| s.row_id()), Some(70));
    let selected = pick(&IDS, 1).unwrap();
    assert_eq!(selected.refresh(&volume, &repeated), None);
}

#[test]
fn refresh_ignores_the_old_row_position() {
    let mut rows = cube_rows();
    let volume = clip_halfspaces(&rows).unwrap();
    let selected = Selection::select(&volume, &IDS, face_of(&volume, 1)).unwrap();

    // Row 10 moves to the end; the row now at its old index bounds no face.
    rows.push(rows[1]);
    rows[1].offset = 2.0;
    let ids = [70, 60, 20, 30, 40, 50, 10];
    let moved = clip_halfspaces(&rows).unwrap();
    assert_eq!(selected.refresh(&moved, &ids), Some(selected));

    // The old index bounds a face again, but row 10 does not.
    rows[1].offset = 1.0;
    rows[6].offset = 2.0;
    let dropped = clip_halfspaces(&rows).unwrap();
    assert_eq!(selected.refresh(&dropped, &ids), None);
}

#[test]
fn margin_is_signed_and_positive_inside() {
    let volume = clip_halfspaces(&cube_rows()).unwrap();
    let selected = Selection::select(&volume, &IDS, face_of(&volume, 1)).unwrap();
    let at = |x, y| selected.margin(&volume, &IDS, [x, y, 0.5]);
    assert_eq!(at(0.25, 0.5), Some(0.75));
    assert_eq!(at(1.0, 0.5), Some(0.0));
    assert_eq!(at(1.5, 0.5), Some(-0.5));
    assert_eq!(at(f64::NAN, 0.5), None);
    assert_eq!(at(0.25, f64::NAN), None);
}

#[test]
fn face_and_margin_follow_the_row_identifier() {
    let mut rows = cube_rows();
    let volume = clip_halfspaces(&rows).unwrap();
    let selected = Selection::select(&volume, &IDS, face_of(&volume, 1)).unwrap();

    let order = [4, 3, 0, 5, 2, 1];
    let shuffled: Vec<_> = order.iter().map(|&i| rows[i]).collect();
    let ids: Vec<_> = order.iter().map(|&i| IDS[i]).collect();
    let reordered = clip_halfspaces(&shuffled).unwrap();
    let face = selected.face(&reordered, &ids).unwrap();
    assert_eq!(ids[face.halfspace_index], 10);
    for (x, expected) in [(0.25, 0.75), (1.0, 0.0), (1.5, -0.5)] {
        let margin = selected.margin(&reordered, &ids, [x, 0.5, 0.5]);
        assert_eq!(margin, Some(expected));
    }

    // A seventh row keeps the cube closed while row 10 moves outside it.
    rows.push(rows[1]);
    rows[1].offset = 2.0;
    let ids = [70, 10, 20, 30, 40, 50, 60];
    let replaced = clip_halfspaces(&rows).unwrap();
    assert_eq!(selected.face(&replaced, &ids), None);
    assert_eq!(selected.margin(&replaced, &ids, [0.5; 3]), None);
}
