//! The programs in `examples/algorithms` (searching, a linked list, graphs, A*, a red-black
//! tree, a B-tree): each prints what its `.out` file says, on every configuration that runs
//! here and at every level. The programs check their own results too (a tree says whether its
//! rules hold), and the `.out` files were read through by hand.

mod common;

use std::fs;
use std::path::Path;

const PROGRAMS: [&str; 6] = ["search", "linked_list", "graphs", "astar", "red_black", "btree"];

#[test]
fn algorithms_print_what_they_should() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("algorithms");
    let runs: Vec<(&str, &common::Config)> = PROGRAMS.iter().flat_map(|p| common::every_level().iter().map(move |c| (*p, c))).collect();
    let failures: Vec<String> = common::parallel_map(&runs, |(program, config)| {
        let expected = common::normalise(&fs::read(dir.join(format!("{program}.out"))).expect("the expected output"));
        let label = format!("{program} on {}", config.label());
        // (a folder for each level and --cpu: they run side by side)
        match common::run_surf_file(&format!("algorithms-{program}{}-{}", config.opt.name(), config.cpu.name()), &dir.join(format!("{program}.sf")), &[], config) {
            Ok(output) if output == expected => None,
            Ok(output) => Some(format!("{label}:\n{}", common::diff_report(&expected, &output))),
            Err(error) => Some(format!("{label}: {error}")),
        }
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{} of {} runs failed:\n{}", failures.len(), runs.len(), failures.join("\n"));
}
