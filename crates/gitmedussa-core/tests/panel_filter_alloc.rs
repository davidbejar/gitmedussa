//! The panel filter costs one pass over the refs and a handful of allocations that do not grow
//! with the number of refs. Counting allocations (per thread, `counting/mod.rs`) guards the cost
//! without depending on the speed of the machine.
mod counting;

use counting::allocations;
use gitmedussa_core::panel::{filter_model, PanelModel, Section};
use gitmedussa_core::{GitRef, ObjectId, RefKind};

fn refs(count: usize) -> Vec<GitRef> {
    let target = ObjectId::from_hex(&"a".repeat(40)).unwrap();
    (0..count)
        .map(|i| {
            let (kind, name) = match i % 10 {
                0..=5 => (RefKind::LocalBranch, format!("team{}/Feature-{i}", i % 17)),
                6..=8 => (
                    RefKind::RemoteBranch,
                    format!("origin/team{}/topic-{i}", i % 13),
                ),
                _ => (
                    RefKind::Tag,
                    format!("v{}.{}.{}", i / 100, i / 10 % 10, i % 10),
                ),
            };
            GitRef {
                kind,
                name,
                target,
                is_checked_out: false,
            }
        })
        .collect()
}

fn filter_allocations(count: usize, text: &str) -> (usize, usize) {
    let model = PanelModel::build(&refs(count), &["origin".to_string()]);
    let before = allocations();
    let started = std::time::Instant::now();
    let result = filter_model(&model, text);
    eprintln!("{count} refs, {text:?}: {:?}", started.elapsed());
    let used = allocations() - before;
    let matches = Section::ALL.iter().map(|&s| result.match_count(s)).sum();
    (used, matches)
}

#[test]
fn filtering_allocates_a_constant_number_of_times_whatever_the_ref_count() {
    for text in ["feature", "TOPIC-4", "v1.", "no-such-ref", "  team3/ "] {
        let (small, small_matches) = filter_allocations(100, text);
        let (large, large_matches) = filter_allocations(1000, text);
        eprintln!("{text:?}: {small} allocations for 100 refs, {large} for 1000");
        assert!(large <= 12, "{text:?}: {large} allocations for 1000 refs");
        assert!(
            large <= small + 2,
            "{text:?}: {small} allocations for 100 refs but {large} for 1000"
        );
        assert!(large_matches >= small_matches);
    }
}

#[test]
fn an_empty_filter_allocates_nothing() {
    let model = PanelModel::build(&refs(1000), &["origin".to_string()]);
    let before = allocations();
    let result = filter_model(&model, "  ");
    assert_eq!(allocations() - before, 0);
    assert!(!result.is_active());
}
