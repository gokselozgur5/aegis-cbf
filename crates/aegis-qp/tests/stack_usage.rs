fn frame_sizes(dwarf: &str) -> Vec<(u64, u64, usize)> {
    let mut frames = Vec::new();
    let mut current = None;
    let mut size = 0usize;
    for line in dwarf.lines() {
        if let Some(range) = fde_range(line) {
            if let Some((start, end)) = current {
                frames.push((start, end, size));
            }
            current = Some(range);
            size = 0;
        } else {
            size = size.max(cfa_extent(line));
        }
    }
    if let Some((start, end)) = current {
        frames.push((start, end, size));
    }
    frames
}

fn fde_range(line: &str) -> Option<(u64, u64)> {
    let pc = line.split("FDE").nth(1)?.split("pc=").nth(1)?;
    let (start, end) = pc.split_once("...")?;
    Some((
        u64::from_str_radix(start.trim(), 16).ok()?,
        u64::from_str_radix(end.trim(), 16).ok()?,
    ))
}

fn cfa_extent(line: &str) -> usize {
    line.split(|c: char| !(c.is_ascii_digit() || c == '+' || c == '-'))
        .filter_map(|token| token.strip_prefix(['+', '-'])?.parse().ok())
        .max()
        .unwrap_or(0)
}

#[test]
fn reads_reported_frame_sizes_from_dwarf_cfi() {
    let dwarf = "FDE cie=0 pc=00020ed8...0002296e\n  CFA=reg7+8: reg264=[CFA-104]\n";
    assert_eq!(frame_sizes(dwarf), vec![(0x20ed8, 0x2296e, 104)]);
}
