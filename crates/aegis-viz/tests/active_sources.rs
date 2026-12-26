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
