//! Layer rules (ADR-0006, docs/14-project-layout.md): which workspace crate may
//! depend on which. Edges are read from `cargo metadata`, so a new
//! `[dependencies]` line that crosses a layer fails here, not in review.
//!
//! The table is deliberately an exact allowlist: a legitimate new edge means
//! editing it, which is the moment to ask whether the layering still holds.
//! Only normal and build dependencies count; dev-dependencies are test-only.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};

use cargo_metadata::{DependencyKind, MetadataCommand};

/// Internal crates each workspace crate may depend on. `tempr` (the binary)
/// is the composition root and is checked separately.
const ALLOWED: &[(&str, &[&str])] = &[
    ("tempr_domain", &[]),
    ("tempr_events", &["tempr_domain"]),
    ("tempr_workspace", &["tempr_domain", "tempr_events"]),
    ("tempr_db", &["tempr_domain"]),
    ("tempr_editor", &["tempr_domain"]),
    ("tempr_intel", &["tempr_domain", "tempr_editor"]),
    (
        "tempr_plugin",
        &["tempr_domain", "tempr_events", "tempr_db"],
    ),
    (
        "tempr_db_postgres",
        &["tempr_db", "tempr_domain", "tempr_events", "tempr_plugin"],
    ),
    (
        "tempr_services",
        &[
            "tempr_domain",
            "tempr_events",
            "tempr_db",
            "tempr_workspace",
            "tempr_intel",
            "tempr_editor",
            "tempr_plugin",
        ],
    ),
    (
        "tempr_ui",
        &[
            "tempr_domain",
            "tempr_events",
            "tempr_services",
            "tempr_plugin",
            "tempr_editor",
            "tempr_intel",
        ],
    ),
    // A plugin crate imports `tempr_plugin` and nothing else internal.
    ("tempr_plugin_export_csv", &["tempr_plugin"]),
];

const COMPOSITION_ROOT: &str = "tempr";
const UI_CRATE: &str = "tempr_ui";
/// The only crates that may name GPUI directly: the views, and the plugin
/// surface that re-exports the element types a panel needs.
const GPUI_USERS: &[&str] = &["tempr_ui", "tempr_plugin"];

/// Direct normal/build dependencies of each workspace crate.
type Graph = BTreeMap<String, BTreeSet<String>>;

fn violations(graph: &Graph) -> Vec<String> {
    let allowed: BTreeMap<&str, BTreeSet<&str>> = ALLOWED
        .iter()
        .map(|(name, deps)| (*name, deps.iter().copied().collect()))
        .collect();
    let mut out = Vec::new();

    for (krate, deps) in graph {
        if krate == COMPOSITION_ROOT {
            continue;
        }
        let Some(permitted) = allowed.get(krate.as_str()) else {
            out.push(format!(
                "`{krate}` is not in the layer table: classify it in ALLOWED"
            ));
            continue;
        };
        for dep in deps {
            let is_internal = graph.contains_key(dep);
            if is_internal && dep == UI_CRATE {
                out.push(format!(
                    "`{krate}` depends on `{UI_CRATE}`: nothing but the binary may"
                ));
            } else if is_internal && !permitted.contains(dep.as_str()) {
                out.push(format!(
                    "`{krate}` depends on `{dep}`: not an allowed layer edge"
                ));
            }
            if dep.starts_with("gpui") && !GPUI_USERS.contains(&krate.as_str()) {
                out.push(format!(
                    "`{krate}` depends on `{dep}`: only {GPUI_USERS:?} may name GPUI"
                ));
            }
        }
    }
    for name in allowed.keys() {
        if !graph.contains_key(*name) {
            out.push(format!(
                "ALLOWED lists `{name}` but no such workspace crate exists"
            ));
        }
    }
    out
}

fn workspace_graph() -> Graph {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let meta = MetadataCommand::new()
        .manifest_path(manifest)
        .no_deps()
        .exec()
        .expect("cargo metadata");
    meta.packages
        .into_iter()
        .map(|pkg| {
            let deps = pkg
                .dependencies
                .into_iter()
                .filter(|d| d.kind != DependencyKind::Development)
                .map(|d| d.name)
                .collect();
            (pkg.name.to_string(), deps)
        })
        .collect()
}

#[test]
fn workspace_respects_layer_rules() {
    let found = violations(&workspace_graph());
    assert!(
        found.is_empty(),
        "layer violations:\n  {}",
        found.join("\n  ")
    );
}

/// The checker itself: a graph that breaks each rule must be reported, or the
/// test above could pass while enforcing nothing.
#[test]
fn checker_flags_each_kind_of_violation() {
    let mut graph: Graph = ALLOWED
        .iter()
        .map(|(n, d)| ((*n).to_owned(), d.iter().map(|s| (*s).to_owned()).collect()))
        .collect();
    graph.insert(
        COMPOSITION_ROOT.into(),
        ALLOWED.iter().map(|(n, _)| (*n).to_owned()).collect(),
    );
    assert!(
        violations(&graph).is_empty(),
        "baseline graph must be clean"
    );

    let cases: &[(&str, &str, &str)] = &[
        ("tempr_services", UI_CRATE, "nothing but the binary"),
        ("tempr_domain", "tempr_db", "not an allowed layer edge"),
        (
            "tempr_plugin_export_csv",
            "tempr_services",
            "not an allowed layer edge",
        ),
        ("tempr_services", "gpui", "may name GPUI"),
    ];
    for (krate, dep, expect) in cases {
        let mut bad = graph.clone();
        bad.get_mut(*krate).unwrap().insert((*dep).to_owned());
        let found = violations(&bad);
        assert!(
            found
                .iter()
                .any(|v| v.contains(krate) && v.contains(expect)),
            "{krate} -> {dep} not flagged: {found:?}"
        );
    }

    let mut unknown = graph.clone();
    unknown.insert("tempr_new".into(), BTreeSet::new());
    assert!(violations(&unknown).iter().any(|v| v.contains("tempr_new")));
}
