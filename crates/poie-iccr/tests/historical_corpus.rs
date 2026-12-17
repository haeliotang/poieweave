// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_ontology::model::Model;
use poie_viability::engine::{run_engine, EngineOptions};
use std::path::Path;

#[test]
fn historical_scenario_corpus_loads_legacy_and_runs_canonically() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut entries: Vec<_> = std::fs::read_dir(&root)
        .expect("scenarios directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("model.toml"))
        .filter(|path| path.exists())
        .collect();
    entries.sort();
    assert!(entries.len() >= 10, "expected historical scenario models, found {}", entries.len());
    for path in &entries {
        let legacy = Model::load(path).unwrap_or_else(|error| panic!("load {}: {error}", path.display()));
        assert!(!legacy.native_semantics, "historical corpus must not opt into native semantics: {}", path.display());
        let mut native = legacy.clone();
        native.native_semantics = true;
        let services: Vec<&str> = legacy.services.keys().map(String::as_str).collect();
        let options = EngineOptions {
            services,
            horizon_s: 120.0,
            failures: vec![],
            resupplies: vec![],
            resources: vec![],
            alternative_pool: vec![],
            battery: None,
            load_kw: 0.0,
        };
        let legacy_outcome = run_engine(&legacy, &options).expect("legacy run");
        let native_outcome = run_engine(&native, &options).expect("native-flag run");
        let legacy_debug = format!("{legacy_outcome:?}");
        let native_debug = format!("{native_outcome:?}");
        assert_eq!(
            legacy_debug,
            native_debug,
            "legacy corpus model outcome changed when only the native flag was toggled: {}",
            path.display()
        );
    }
}
