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
];

/// Plugin crates are found by location, not by name: every workspace member
/// under this directory imports `tempr_plugin` and nothing else internal, so a
/// new plugin needs no entry in `ALLOWED` and cannot widen its own edges.
const PLUGIN_DIR: &str = "plugins";
const PLUGIN_API: &str = "tempr_plugin";
const COMPOSITION_ROOT: &str = "tempr";
const UI_CRATE: &str = "tempr_ui";
/// The only crates that may name GPUI directly: the views, and the plugin
/// surface that re-exports the element types a panel needs.
const GPUI_USERS: &[&str] = &["tempr_ui", "tempr_plugin"];

/// Direct normal/build dependencies of each workspace crate.
type Graph = BTreeMap<String, BTreeSet<String>>;

fn violations(graph: &Graph, plugins: &BTreeSet<String>) -> Vec<String> {
    let allowed: BTreeMap<&str, BTreeSet<&str>> = ALLOWED
        .iter()
        .map(|(name, deps)| (*name, deps.iter().copied().collect()))
        .collect();
    let plugin_edges = BTreeSet::from([PLUGIN_API]);
    let mut out = Vec::new();

    for (krate, deps) in graph {
        if krate == COMPOSITION_ROOT {
            continue;
        }
        let permitted = if plugins.contains(krate) {
            &plugin_edges
        } else if let Some(permitted) = allowed.get(krate.as_str()) {
            permitted
        } else {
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

/// The dependency graph plus the set of crates that live under `PLUGIN_DIR`.
fn workspace_graph() -> (Graph, BTreeSet<String>) {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let meta = MetadataCommand::new()
        .manifest_path(manifest)
        .no_deps()
        .exec()
        .expect("cargo metadata");
    let mut graph = Graph::new();
    let mut plugins = BTreeSet::new();
    for pkg in &meta.packages {
        let deps = pkg
            .dependencies
            .iter()
            .filter(|d| d.kind != DependencyKind::Development)
            .map(|d| d.name.clone())
            .collect();
        graph.insert(pkg.name.to_string(), deps);
        let in_plugin_dir = pkg
            .manifest_path
            .strip_prefix(&meta.workspace_root)
            .is_ok_and(|rel| rel.starts_with(PLUGIN_DIR));
        if in_plugin_dir {
            plugins.insert(pkg.name.to_string());
        }
    }
    (graph, plugins)
}

#[test]
fn workspace_respects_layer_rules() {
    let (graph, plugins) = workspace_graph();
    assert!(
        !plugins.is_empty(),
        "no crate found under `{PLUGIN_DIR}/`: the plugin rule would check nothing"
    );
    let found = violations(&graph, &plugins);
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
    // A plugin crate that is deliberately absent from `ALLOWED`.
    graph.insert(
        "tempr_plugin_demo".into(),
        BTreeSet::from([PLUGIN_API.into()]),
    );
    let plugins = BTreeSet::from(["tempr_plugin_demo".to_owned()]);
    graph.insert(COMPOSITION_ROOT.into(), graph.keys().cloned().collect());
    assert!(
        violations(&graph, &plugins).is_empty(),
        "baseline graph must be clean"
    );

    let cases: &[(&str, &str, &str)] = &[
        ("tempr_services", UI_CRATE, "nothing but the binary"),
        ("tempr_domain", "tempr_db", "not an allowed layer edge"),
        (
            "tempr_plugin_demo",
            "tempr_services",
            "not an allowed layer edge",
        ),
        ("tempr_plugin_demo", "gpui", "may name GPUI"),
        ("tempr_services", "gpui", "may name GPUI"),
    ];
    for (krate, dep, expect) in cases {
        let mut bad = graph.clone();
        bad.get_mut(*krate).unwrap().insert((*dep).to_owned());
        let found = violations(&bad, &plugins);
        assert!(
            found
                .iter()
                .any(|v| v.contains(krate) && v.contains(expect)),
            "{krate} -> {dep} not flagged: {found:?}"
        );
    }

    let mut unknown = graph.clone();
    unknown.insert("tempr_new".into(), BTreeSet::new());
    assert!(
        violations(&unknown, &plugins)
            .iter()
            .any(|v| v.contains("tempr_new"))
    );
}
