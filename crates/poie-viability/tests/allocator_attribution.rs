// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 8: allocator-level attribution for one canonical creation run.
use poie_ontology::model::{Model, ModelDoc};
use poie_viability::engine::{
    run_engine_with_repair_group_native, EngineOptions, ExplicitRepairGroup, ExplicitRepairTask, RepairLifecycleMode,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAllocator;
static TOTAL_ALLOC: AtomicUsize = AtomicUsize::new(0);
static TOTAL_DEALLOC: AtomicUsize = AtomicUsize::new(0);
static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            TOTAL_ALLOC.fetch_add(layout.size(), Ordering::Relaxed);
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        TOTAL_DEALLOC.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(pointer, layout, new_size) };
        if !result.is_null() {
            TOTAL_ALLOC.fetch_add(new_size, Ordering::Relaxed);
            TOTAL_DEALLOC.fetch_add(layout.size(), Ordering::Relaxed);
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        result
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        if !pointer.is_null() {
            TOTAL_ALLOC.fetch_add(layout.size(), Ordering::Relaxed);
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        }
        pointer
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn canonical_creation_run_has_allocator_attributed_bytes() {
    let text = r#"
schema = "poie.physical-ontology/0.3"
name = "allocator-attribution"
native_semantics = true

[[resource]]
id = "steel"
unit = "item"

[[resource]]
id = "marker"
unit = "item"

[[asset]]
id = "bootstrap"
kind = "press"
status = "available"
provides = ["stamp"]

[[lot]]
id = "lot0"
resource = "steel"
quantity = "2 item"
quality = "accepted"

[[process]]
id = "make-press"
inputs = [{ resource = "steel", quantity = "1 item" }]
outputs = [{ resource = "marker", quantity = "1 item" }]
requires_capabilities = ["stamp"]
duration = "10 s"
verification = "demonstrated"

[[process.creates_asset]]
kind = "press"
count = 1
provides = ["stamp"]
verified_on_completion = true
[process.creates_asset.capability_verification]
stamp = "verified"
"#;
    let doc: ModelDoc = toml::from_str(text).expect("doc");
    let model = Model::from_doc(doc).expect("model");
    let tasks = vec![ExplicitRepairTask {
        task_id: "t0".into(),
        process: "make-press".into(),
        duration_s: 10.0,
        robot_alternatives: vec!["bootstrap".into()],
        requires: vec![],
        steps: vec![],
    }];
    let group = ExplicitRepairGroup {
        group_id: "allocator".into(),
        restoration_target: "bootstrap".into(),
        lifecycle: RepairLifecycleMode::TaskRelease,
        tasks,
    };
    let options = EngineOptions {
        services: vec![],
        horizon_s: 3600.0,
        failures: vec![],
        resupplies: vec![],
        resources: vec!["bootstrap".into()],
        alternative_pool: vec![],
        battery: None,
        load_kw: 0.0,
    };
    let alloc_before = TOTAL_ALLOC.load(Ordering::Relaxed);
    let dealloc_before = TOTAL_DEALLOC.load(Ordering::Relaxed);
    let count_before = ALLOC_COUNT.load(Ordering::Relaxed);
    let native = run_engine_with_repair_group_native(&model, &options, &group).expect("run");
    let alloc_delta = TOTAL_ALLOC.load(Ordering::Relaxed) - alloc_before;
    let dealloc_delta = TOTAL_DEALLOC.load(Ordering::Relaxed) - dealloc_before;
    let count_delta = ALLOC_COUNT.load(Ordering::Relaxed) - count_before;
    eprintln!("canonical creation run allocations: bytes={alloc_delta} dealloc={dealloc_delta} count={count_delta}");
    assert_eq!(native.created_assets.len(), 1);
    assert!(alloc_delta > 0, "canonical run must allocate tracked bytes");
    assert!(count_delta > 0);
    assert!(dealloc_delta > 0, "run should release some allocations");
}
