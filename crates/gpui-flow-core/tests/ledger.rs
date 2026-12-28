//! The ledgers in `docs` say what the port did with each part and each test of xyflow. A status
//! that names a Rust test or a case file has to point at something that exists, and no row may be
//! left without one.

use std::path::Path;

/// The statuses are described in `tools/ledger.mjs`. Paths start at the root of the repository.
fn problem(root: &Path, status: &str) -> Option<&'static str> {
    let (kind, rest) = status.split_once(':').unwrap_or((status, ""));
    match kind {
        "pending" | "exists" => Some("no proof yet"),
        "n/a" if !rest.is_empty() => None,
        "recorded" if root.join(rest).is_file() => None,
        "recorded" => Some("no such case file"),
        "ported" => {
            let Some((file, name)) = rest.split_once("::") else {
                return Some("expected <file>::<test fn>");
            };
            let source = std::fs::read_to_string(root.join(file)).unwrap_or_default();
            (!source.contains(&format!("fn {name}("))).then_some("no such Rust test")
        }
        _ => Some("unknown status"),
    }
}

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_status_points_at_something() {
    for ledger in ["docs/api-ledger.tsv", "docs/test-ledger.tsv"] {
        let text = std::fs::read_to_string(root().join(ledger)).unwrap();
        let bad: Vec<String> = text
            .lines()
            .skip(1)
            .filter_map(|line| {
                let status = line.rsplit('\t').next()?;
                problem(&root(), status).map(|why| format!("{why}: {line}"))
            })
            .collect();
        assert!(bad.is_empty(), "{ledger}\n{}", bad.join("\n"));
    }
}

#[test]
fn a_wrong_status_is_reported() {
    let good = "ported:crates/gpui-flow-core/tests/store.rs::builds_the_node_lookup";
    assert_eq!(problem(&root(), good), None);
    for status in [
        "ported:crates/gpui-flow-core/tests/store.rs::nope",
        "recorded:nope.json",
        "n/a",
        "exists",
        "exists:Background",
        "pending",
        "done",
    ] {
        assert!(problem(&root(), status).is_some(), "{status}");
    }
}
