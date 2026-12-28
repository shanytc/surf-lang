//! The README and the docs are the language's de facto spec: every ```c example in README.md,
//! docs/*.md and docs/guide/*.md must be followed by a ```bash block holding its output, and compiling and
//! running the example with every backend must print that output (compared line by line,
//! ignoring trailing whitespace and trailing blank lines).

mod common;

struct Example {
    file: String,
    title: String,
    line: usize,
    code: String,
    output: Option<String>,
}

#[test]
fn readme_examples_print_their_documented_output() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![root.join("README.md")];
    let folder = |name: &str| std::fs::read_dir(root.join(name)).unwrap_or_else(|e| panic!("{name}: {e}")).filter_map(|e| e.ok().map(|e| e.path()));
    let mut docs: Vec<_> = folder("docs").chain(folder("docs/guide")).collect();
    docs.retain(|p| p.extension().is_some_and(|e| e == "md"));
    docs.sort();
    files.extend(docs);

    let mut examples = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path).unwrap();
        let name = path.strip_prefix(root).unwrap().display().to_string().replace('\\', "/");
        examples.extend(extract_examples(&text, &name));
    }
    // (the guide's are most of them: none found there would say that it moved)
    assert!(examples.iter().filter(|e| e.file.starts_with("docs/guide/")).count() > 50, "few ```c examples found in docs/guide/");

    let failures: Vec<String> = common::parallel_map(&examples.iter().enumerate().collect::<Vec<_>>(), |(i, ex)| {
        let at = format!("\"{}\" ({} line {})", ex.title, ex.file, ex.line);
        let Some(documented) = &ex.output else {
            return Some(format!("{at}: no ```bash output block follows this example"));
        };
        let problems: Vec<String> = common::every_level()
            .iter()
            .filter_map(|config| {
                let label = config.label();
                match common::run_surf(&format!("readme/{i}"), &ex.code, config) {
                    Ok(actual) if loose(&actual) == loose(documented) => None,
                    Ok(actual) => Some(format!("{label}: output differs from the documented output\n{}", common::diff_report(&loose(documented), &loose(&actual)))),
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
        panic!("{} of {} documented examples are wrong:\n\n{}\n", failures.len(), examples.len(), failures.join("\n\n"));
    }
}

/// Pair each ```c block with the ```bash block right after it (blank lines allowed between).
fn extract_examples(text: &str, file: &str) -> Vec<Example> {
    let lines: Vec<&str> = text.lines().collect();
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
            examples.push(Example { file: file.to_string(), title: title.clone(), line: start, code, output });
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
