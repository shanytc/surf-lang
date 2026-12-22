//! Surf's own math functions (`src/frontend/math.sf`) give the double nearest the true value, the
//! same on every target, backend and optimization level.
//!
//! `tests/math/values.sf` prints C's math functions' results (`exp`, `sin`, `pow`, ...) for
//! chosen inputs, as their bits: each function's extremes and special values, halfway and exact
//! cases, angles next to multiples of pi/2, and values drawn at random. Every configuration must
//! print `tests/math/expected.txt`, which `scripts/math_values.py` works out with mpmath: the C
//! libraries' own functions aren't correctly rounded, so here no C program can be the reference.

mod common;

use std::path::Path;

#[test]
fn math_gives_the_nearest_double_everywhere() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("math");
    let expected = common::normalise(&std::fs::read(dir.join("expected.txt")).expect("tests/math/expected.txt"));
    let program = dir.join("values.sf");
    let failures: Vec<String> = common::parallel_map(common::every_level(), |config| {
        let name = format!("math-{}", config.label().replace(['/', '+'], "-"));
        match common::run_surf_file(&name, &program, &[], config) {
            Ok(out) if common::normalise(out.as_bytes()) == expected => None,
            Ok(out) => Some(format!("{}:\n{}", config.label(), common::diff_report(&expected, &common::normalise(out.as_bytes())))),
            Err(e) => Some(format!("{}: {e}", config.label())),
        }
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{} configurations differ from tests/math/expected.txt:\n\n{}", failures.len(), failures.join("\n\n"));
}
