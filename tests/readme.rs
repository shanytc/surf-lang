//! The README is the language's de facto spec: every ```c example must be followed by a
//! ```bash block holding its output, and compiling and running the example with every backend
//! must print that output (compared line by line, ignoring trailing whitespace and trailing
//! blank lines).

mod common;

struct Example {
    title: String,
    line: usize,
    code: String,
    output: Option<String>,
}

#[cfg(windows)]
#[test]
fn readme_examples_print_their_documented_output() {
    let readme = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let examples = extract_examples(&readme);
    assert!(!examples.is_empty(), "no ```c examples found in README.md");

    let failures: Vec<String> = common::parallel_map(&examples.iter().enumerate().collect::<Vec<_>>(), |(i, ex)| {
        let at = format!("\"{}\" (README.md line {})", ex.title, ex.line);
        let Some(documented) = &ex.output else {
            return Some(format!("{at}: no ```bash output block follows this example"));
        };
        let problems: Vec<String> = common::BACKENDS
            .iter()
            .filter_map(|&backend| {
                let label = common::backend_name(backend);
                match common::run_sulfur(&format!("readme/{i}"), &ex.code, backend) {
                    Ok(actual) if loose(&actual) == loose(documented) => None,
                    Ok(actual) => Some(format!("{label}: output differs from the README\n{}", common::diff_report(&loose(documented), &loose(&actual)))),
                    Err(e) => Some(format!("{label}: {e}")),
                }
            })
            .collect();
        (!problems.is_empty()).then(|| format!("{at}:\n{}", problems.join("\n")))
    })
    .into_iter()
    .flatten()
    .collect();

    if !failures.is_empty() {
        panic!("{} of {} README examples are wrong:\n\n{}\n", failures.len(), examples.len(), failures.join("\n\n"));
    }
}

/// Pair each ```c block with the ```bash block right after it (blank lines allowed between).
fn extract_examples(readme: &str) -> Vec<Example> {
    let lines: Vec<&str> = readme.lines().collect();
    let mut examples = Vec::new();
    let mut title = String::from("(top)");
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with('#') {
            title = line.trim_start_matches('#').trim().to_string();
        }
        if line == "```c" {
            let start = i + 1;
            let (code, next) = fenced_body(&lines, start);
            let mut j = next;
            while j < lines.len() && lines[j].trim().is_empty() {
                j += 1;
            }
            let output = if j < lines.len() && lines[j].trim() == "```bash" {
                let (out, after) = fenced_body(&lines, j + 1);
                i = after;
                Some(out)
            } else {
                i = next;
                None
            };
            examples.push(Example { title: title.clone(), line: start, code, output });
            continue;
        }
        i += 1;
    }
    examples
}

/// Lines from `start` up to the closing ``` fence; returns (body, index after the fence).
fn fenced_body(lines: &[&str], start: usize) -> (String, usize) {
    let mut end = start;
    while end < lines.len() && lines[end].trim() != "```" {
        end += 1;
    }
    (lines[start..end].join("\n") + "\n", end + 1)
}

fn loose(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let keep = lines.iter().rposition(|l| !l.is_empty()).map_or(0, |p| p + 1);
    lines[..keep].join("\n")
}
