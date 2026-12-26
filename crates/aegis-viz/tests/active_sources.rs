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
