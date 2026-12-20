use aegis_linalg::Mat;
use aegis_qp::QpProblem;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

fn scratch(prefix: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "{prefix}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const TARGET: &str = "thumbv7em-none-eabihf";
const FLAGS: &str = "-C panic=abort -C opt-level=3 -C debuginfo=1 -C codegen-units=1";

fn rustc() -> Command {
    Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into()))
}

fn run(command: &mut Command) {
    let output = command.output().expect("launch tool");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn llvm_bin(tool: &str) -> PathBuf {
    let sysroot = String::from_utf8(
        rustc()
            .args(["--print", "sysroot"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let version = String::from_utf8(rustc().arg("-vV").output().unwrap().stdout).unwrap();
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .unwrap();
    Path::new(sysroot.trim())
        .join("lib/rustlib")
        .join(host)
        .join("bin")
        .join(tool)
}

fn compile_arm_lib(name: &str, src: &Path, extras: &[&Path], out: &Path) {
    let mut command = rustc();
    command.args(["--edition=2021", "--crate-type=lib", "--target", TARGET]);
    command.args(["-C", "panic=abort", "-C", "opt-level=3"]);
    command.args([
        "-C",
        "debuginfo=1",
        "-C",
        "codegen-units=1",
        "--crate-name",
        name,
    ]);
    for extra in extras {
        let crate_name = extra.file_stem().unwrap().to_string_lossy();
        command.arg("--extern").arg(format!(
            "{}={}",
            crate_name.trim_start_matches("lib"),
            extra.display()
        ));
    }
    run(command.arg(src).arg("-o").arg(out));
}

const PROBE: &str = "#![no_std]\n#![no_main]\nuse aegis_linalg::Mat;\nuse aegis_qp::QpProblem;\n#[panic_handler]\nfn panic(_: &core::panic::PanicInfo<'_>) -> ! { loop {} }\n#[no_mangle]\npub extern \"C\" fn probe_solve() -> f64 {\n    let qp = QpProblem::<2, 3> { h: Mat { data: [[1.0, 0.0], [0.0, 1.0]] }, c: Mat { data: [[-0.25], [-0.5]] }, a: Mat { data: [[1.0, 0.0], [2.0, 0.0], [0.0, 1.0]] }, b: Mat { data: [[1.0], [2.0], [1.0]] }, active_rows: 3 };\n    match qp.solve_active_set(16, 16) { Ok(sol) => sol.primal.data[0][0], Err(_) => -1.0 }\n}\n";

const PAINT: u8 = 0xA5;
const WATERMARK_BYTES: usize = 64 * 1024;

#[inline(never)]
fn paint_stack() -> *mut u8 {
    let mut buf = [PAINT; WATERMARK_BYTES];
    let ptr = buf.as_mut_ptr();
    black_box(&mut buf);
    ptr
}

#[inline(never)]
fn stack_watermark(ptr: *mut u8) -> usize {
    let slice = unsafe { std::slice::from_raw_parts(ptr, WATERMARK_BYTES) };
    slice
        .iter()
        .rev()
        .take_while(|byte| **byte != PAINT)
        .count()
}

fn representative_solve() -> f64 {
    let qp = QpProblem::<2, 3> {
        h: Mat {
            data: [[1.0, 0.0], [0.0, 1.0]],
        },
        c: Mat {
            data: [[-0.25], [-0.5]],
        },
        a: Mat {
            data: [[1.0, 0.0], [2.0, 0.0], [0.0, 1.0]],
        },
        b: Mat {
            data: [[1.0], [2.0], [1.0]],
        },
        active_rows: 3,
    };
    qp.solve_active_set(16, 16).unwrap().primal.data[0][0]
}

fn arm_image() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = scratch("aegis-stack-probe");
    let linalg = dir.join("libaegis_linalg.rlib");
    compile_arm_lib(
        "aegis_linalg",
        &root.join("crates/aegis-linalg/src/lib.rs"),
        &[],
        &linalg,
    );
    compile_arm_lib(
        "aegis_qp",
        &root.join("crates/aegis-qp/src/lib.rs"),
        &[&linalg],
        &dir.join("libaegis_qp.rlib"),
    );
    link_arm_probe(&dir)
}

fn named_frames(elf: &Path) -> Vec<(String, usize)> {
    let nm = Command::new(llvm_bin("llvm-nm"))
        .args(["--demangle", "--defined-only"])
        .arg(elf)
        .output()
        .unwrap();
    let symbols: Vec<(u64, String)> = String::from_utf8(nm.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let addr = u64::from_str_radix(parts.next()?, 16).ok()?;
            let _kind = parts.next()?;
            Some((addr, parts.collect::<Vec<_>>().join(" ")))
        })
        .collect();
    frame_sizes(&objdump(&["--dwarf=frames"], elf))
        .into_iter()
        .filter(|(start, _, _)| *start != 0)
        .filter_map(|(start, _, size)| {
            let name = symbols.iter().find(|(addr, _)| *addr == start)?.1.clone();
            Some((name, size))
        })
        .collect()
}

fn objdump(args: &[&str], image: &Path) -> String {
    let output = Command::new(llvm_bin("llvm-objdump"))
        .args(args)
        .arg(image)
        .output()
        .expect("run llvm-objdump");
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn link_arm_probe(dir: &Path) -> PathBuf {
    let src = dir.join("probe.rs");
    std::fs::write(&src, PROBE).unwrap();
    let elf = dir.join("probe.elf");
    let mut command = rustc();
    command.args(["--edition=2021", "--crate-type=bin", "--target", TARGET]);
    command.args([
        "-C",
        "panic=abort",
        "-C",
        "opt-level=3",
        "-C",
        "debuginfo=1",
    ]);
    command.args([
        "-C",
        "codegen-units=1",
        "-C",
        "link-arg=--entry=probe_solve",
    ]);
    for name in ["aegis_qp", "aegis_linalg"] {
        command.arg("--extern").arg(format!(
            "{name}={}",
            dir.join(format!("lib{name}.rlib")).display()
        ));
    }
    run(command.arg(&src).arg("-o").arg(&elf));
    elf
}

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

fn indirect_calls(disasm: &str) -> Vec<(String, String)> {
    let mut caller = String::new();
    let mut calls = Vec::new();
    for line in disasm.lines() {
        if let Some(name) = function_label(line) {
            caller = name;
        } else if line.split_whitespace().any(|token| token == "blx") {
            calls.push((caller.clone(), line.trim().to_string()));
        }
    }
    calls
}

fn direct_calls(disasm: &str) -> Vec<(String, String)> {
    let mut caller = String::new();
    let mut calls = Vec::new();
    for line in disasm.lines() {
        if let Some(name) = function_label(line) {
            caller = name;
        } else if let Some(callee) = branch_target(line, "bl") {
            calls.push((caller.clone(), callee));
        }
    }
    calls
}

fn function_label(line: &str) -> Option<String> {
    let label = line.trim().strip_suffix(':')?;
    symbol_name(label)
}

fn branch_target(line: &str, mnemonic: &str) -> Option<String> {
    if !line.split_whitespace().any(|token| token == mnemonic) {
        return None;
    }
    symbol_name(line)
}

fn symbol_name(text: &str) -> Option<String> {
    let start = text.find('<')?;
    let end = text.rfind('>')?;
    Some(text[start + 1..end].to_string())
}

fn path_bound(root: &str, frames: &[(String, usize)], calls: &[(String, String)]) -> Option<usize> {
    fn walk(
        name: &str,
        frames: &[(String, usize)],
        calls: &[(String, String)],
        stack: &mut Vec<String>,
    ) -> Option<usize> {
        if stack.iter().any(|seen| seen == name) {
            return None;
        }
        let own = frames
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, size)| *size)
            .unwrap_or(0);
        stack.push(name.to_string());
        let mut nested = 0usize;
        for (_, callee) in calls.iter().filter(|(caller, _)| caller == name) {
            nested = nested.max(walk(callee, frames, calls, stack)?);
        }
        stack.pop();
        Some(own + nested)
    }
    walk(root, frames, calls, &mut Vec::new())
}

fn braced_count(instr: &str) -> usize {
    instr
        .split_once('{')
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(list, _)| {
            list.split(',')
                .filter(|part| !part.trim().is_empty())
                .count()
        })
        .unwrap_or(0)
}

fn hash_imm(instr: &str) -> usize {
    instr
        .rsplit_once('#')
        .and_then(|(_, raw)| {
            let raw = raw.trim();
            raw.strip_prefix("0x")
                .and_then(|hex| usize::from_str_radix(hex, 16).ok())
                .or_else(|| raw.parse().ok())
        })
        .unwrap_or(0)
}

fn stack_bytes(instr: &str) -> Option<usize> {
    if instr.starts_with("vpush") {
        Some(braced_count(instr) * 8)
    } else if instr.starts_with("push") {
        Some(braced_count(instr) * 4)
    } else if instr.starts_with("sub\tsp,")
        || instr.starts_with("sub.w\tsp,")
        || instr.starts_with("subw\tsp,")
    {
        Some(hash_imm(instr))
    } else {
        None
    }
}

fn insn(line: &str) -> &str {
    line.split_once(':')
        .map(|(_, rest)| rest.trim())
        .unwrap_or("")
}

fn prologue_frames(disasm: &str) -> Vec<(String, usize)> {
    let mut frames = Vec::new();
    let mut current = None;
    let mut open = false;
    for line in disasm.lines() {
        if let Some(name) = function_label(line) {
            if let Some(frame) = current.take() {
                frames.push(frame);
            }
            current = Some((name, 0usize));
            open = true;
        } else if open {
            let instr = insn(line);
            if let Some((_, size)) = current.as_mut() {
                if let Some(bytes) = stack_bytes(instr) {
                    *size += bytes;
                } else if instr != "mov\tr7, sp" && !instr.is_empty() {
                    open = false;
                }
            }
        }
    }
    if let Some(frame) = current {
        frames.push(frame);
    }
    frames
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

#[test]
fn reads_stack_bytes_from_push_and_sp_adjustments() {
    assert_eq!(stack_bytes("push\t{r7, lr}"), Some(8));
    assert_eq!(stack_bytes("vpush\t{d8, d9}"), Some(16));
    assert_eq!(stack_bytes("sub\tsp, #0xd0"), Some(0xd0));
    assert_eq!(stack_bytes("sub.w\tsp, sp, #0x6a8"), Some(0x6a8));
    assert_eq!(stack_bytes("sub.w\tr12, r1, #0x433"), None);
}

#[test]
fn sums_prologue_stack_allocation_for_each_function() {
    let disasm = "\
00025b40 <probe_solve>:\n\
   25b40:\tpush\t{r7, lr}\n\
   25b42:\tmov\tr7, sp\n\
   25b44:\tsub\tsp, #0xd0\n\
   25ba2:\tbl\t0x20638 <solve>\n";
    assert_eq!(prologue_frames(disasm), vec![("probe_solve".into(), 216)]);
}

#[test]
fn sums_stack_allocation_after_frame_pointer_setup() {
    let disasm = "\
00020638 <solve_active_set_with_trace>:\n\
   20638:\tpush\t{r4, r5, r6, r7, lr}\n\
   2063a:\tadd\tr7, sp, #0xc\n\
   2063c:\tpush.w\t{r8, r9, r10, r11}\n\
   20640:\tsub\tsp, #0x4\n\
   20642:\tvpush\t{d8, d9, d10, d11, d12, d13, d14, d15}\n\
   20646:\tsub.w\tsp, sp, #0x6a8\n\
   2064a:\tmov\tr4, r0\n";
    assert_eq!(
        prologue_frames(disasm),
        vec![("solve_active_set_with_trace".into(), 1808)]
    );
}

#[test]
fn reads_direct_calls_from_disassembly() {
    let disasm = "\
000233a0 <probe_solve>:\n\
   233b0: bl 0x20ed8 <<aegis_qp::problem::QpProblem<2, 3>>::search_direction>\n\
   233c0: blx r3\n";
    assert_eq!(
        direct_calls(disasm),
        vec![(
            "probe_solve".into(),
            "<aegis_qp::problem::QpProblem<2, 3>>::search_direction".into()
        )]
    );
}

#[test]
fn sums_reported_frames_along_a_nested_call_path() {
    let frames = vec![
        ("probe_solve".into(), 104),
        ("search_direction".into(), 104),
        ("ldlt_solve".into(), 48),
    ];
    let calls = vec![
        ("probe_solve".into(), "search_direction".into()),
        ("search_direction".into(), "ldlt_solve".into()),
    ];
    assert_eq!(path_bound("probe_solve", &frames, &calls), Some(256));
}

#[test]
fn locates_llvm_objdump_beside_the_rustc_sysroot() {
    assert!(llvm_bin("llvm-objdump").is_file());
    assert!(FLAGS.contains("opt-level=3"));
    assert_eq!(TARGET, "thumbv7em-none-eabihf");
}

#[test]
fn compiles_linalg_for_the_embedded_target() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../aegis-linalg/src/lib.rs");
    let out = scratch("aegis-stack-linalg").join("libaegis_linalg.rlib");
    compile_arm_lib("aegis_linalg", &src, &[], &out);
    assert!(out.is_file());
}

#[test]
fn probe_source_solves_a_fixed_two_variable_problem() {
    assert!(PROBE.contains("solve_active_set(16, 16)"));
    assert!(PROBE.contains("probe_solve"));
}

#[test]
fn links_an_embedded_probe_that_calls_the_active_set_solver() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = scratch("aegis-stack-probe");
    let linalg = dir.join("libaegis_linalg.rlib");
    compile_arm_lib(
        "aegis_linalg",
        &root.join("crates/aegis-linalg/src/lib.rs"),
        &[],
        &linalg,
    );
    compile_arm_lib(
        "aegis_qp",
        &root.join("crates/aegis-qp/src/lib.rs"),
        &[&linalg],
        &dir.join("libaegis_qp.rlib"),
    );
    let elf = link_arm_probe(&dir);
    assert!(elf.is_file());
    let frames = named_frames(&elf);
    assert!(frames
        .iter()
        .any(|(name, size)| name == "probe_solve" && *size > 0));
}

#[test]
fn collects_reported_frame_sizes_and_bounds_each_call_path() {
    let elf = arm_image();
    let frames = named_frames(&elf);
    let calls = direct_calls(&objdump(&["-d", "--demangle", "--no-show-raw-insn"], &elf));
    eprintln!("target={TARGET} flags={FLAGS}");
    for root in [
        "probe_solve",
        "<aegis_qp::problem::QpProblem<2, 3>>::search_direction",
        "<aegis_qp::problem::QpProblem<2, 3>>::kkt_residuals",
    ] {
        if frames.iter().any(|(name, _)| name == root) {
            let bound = path_bound(root, &frames, &calls).expect(root);
            eprintln!("path {root} bound={bound}");
            assert!(bound > 0);
        }
    }
    assert!(path_bound("probe_solve", &frames, &calls).unwrap() > 0);
}

#[test]
fn path_bound_covers_probe_and_solver_stack_allocations() {
    let elf = arm_image();
    let disasm = objdump(&["-d", "--demangle", "--no-show-raw-insn"], &elf);
    assert!(disasm.contains("sub\tsp, #0xd0"));
    assert!(disasm.contains("sub.w\tsp, sp, #0x6a8"));
    let frames = named_frames(&elf);
    let calls = direct_calls(&disasm);
    let bound = path_bound("probe_solve", &frames, &calls).unwrap();
    assert!(bound >= 0xd0 + 0x6a8);
}

#[test]
fn reports_unknown_indirect_calls_separately() {
    let disasm = "000233a0 <probe_solve>:\n   233c0: blx r3\n";
    assert_eq!(
        indirect_calls(disasm),
        vec![("probe_solve".into(), "233c0: blx r3".into())]
    );
    let elf = arm_image();
    let reported = indirect_calls(&objdump(&["-d", "--demangle", "--no-show-raw-insn"], &elf));
    eprintln!("unknown indirect calls: {}", reported.len());
    for (caller, site) in &reported {
        eprintln!("indirect {caller}: {site}");
    }
}

#[test]
fn measures_a_representative_stack_watermark() {
    let ptr = paint_stack();
    black_box(representative_solve());
    assert!(stack_watermark(ptr) > 0);
}

#[test]
fn reports_indirect_calls_and_cross_checks_stack_watermark() {
    let elf = arm_image();
    let frames = named_frames(&elf);
    let calls = direct_calls(&objdump(&["-d", "--demangle", "--no-show-raw-insn"], &elf));
    let indirect = indirect_calls(&objdump(&["-d", "--demangle", "--no-show-raw-insn"], &elf));
    let bound = path_bound("probe_solve", &frames, &calls).unwrap();
    let ptr = paint_stack();
    black_box(representative_solve());
    let watermark = stack_watermark(ptr);
    eprintln!("target={TARGET} flags={FLAGS} bound={bound} watermark={watermark}");
    eprintln!("unknown indirect calls: {}", indirect.len());
    assert!(watermark > 0);
    assert!(watermark <= bound);
}
