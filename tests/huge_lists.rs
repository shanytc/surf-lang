//! Lists of more than 2 GB (more bytes than an int counts) work at every level. Only a few of their
//! places are touched, so little memory is really used.

mod common;

use common::*;

/// Structs of 64 bytes (a place is a shift away) and of 72 (a product).
fn program(fields: usize) -> String {
    let more: String = (0..fields - 2).map(|k| format!("m{k}: i64, ")).collect();
    format!(
        "struct R {{ a: i64, {more}h: i64 }}
fn near_end(l: list[R], n: int) -> i64 {{
    let t: i64 = 0;
    for i in n - 1000..n {{ l[i].a = i; l[i].h = 1; }}
    for i in n - 1000..n {{ t += l[i].a * l[i].h; }}
    return t;
}}
fn main() {{
    let l: list[R] = [];
    let n = 36000000;
    l.reserve(n);
    l.count = n;
    print(near_end(l, n));
    let i = 5;
    while i < n {{ l[i].a = i; l[i].h = 2; i += 4999999; }}
    let t: i64 = 0;
    i = 5;
    while i < n {{ t += l[i].a * l[i].h; i += 4999999; }}
    print(t, \" \", l[-5].a, \" \", l[n - 7].a);
    l[-5].m0 = 9;
    print(l[35999995].m0);
    let p = &l[0];
    print((p + 34999998).a, \" \", p[34999998].h);
    l.pop();
    l.append(R {{ a: 77 }});
    print(l[-1].a, \" \", l[n - 1].h, \" \", len(l));
}}
"
    )
}

const EXPECTED: &str = "35999499500\n280000024 35999995 35999993\n9\n34999998 2\n77 0 36000000\n";

#[test]
fn lists_of_more_than_2_gb_work() {
    // (one at a time: each asks the system for that much)
    for config in every_level() {
        if config.target.is_64_bit() {
            for fields in [8, 9] {
                let name = format!("huge_list_{fields}");
                let got = run_surf(&name, &program(fields), config).unwrap_or_else(|e| panic!("{}: {e}", config.label()));
                assert_eq!(got.replace("\r\n", "\n"), EXPECTED, "{} ({fields} fields)", config.label());
            }
        }
    }
}
