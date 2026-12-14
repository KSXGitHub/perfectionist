//! Each kind of hole, as the binary prints it.

use super::test_fixtures::{Repository, assert_holes};
use serde_json::json;
use text_block_macros::text_block_fnl;

/// A line, a region and a condition the change adds, each printed with
/// what never happened there, in order of where they start. The region
/// and the condition on the line the change keeps are not the change's.
#[test]
fn every_kind_of_hole_printed() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write("src/lib.rs", "one\ntwo\nthree\n");
    repository.export(vec![(
        "src/lib.rs",
        json!([
            [1, 1, 2, true, true, false],
            [1, 5, 0, true, true, false],
            [1, 9, 2, true, false, false],
            [1, 12, 0, false, false, false],
            [2, 1, 2, true, true, false],
            [2, 6, 0, true, true, false],
            [2, 9, 2, true, false, false],
            [2, 12, 0, false, false, false],
            [3, 1, 0, true, true, false],
            [3, 9, 0, false, false, false],
        ]),
        json!([[1, 2, 1, 4, 2, 0, 0, 0, 4], [2, 2, 2, 4, 0, 2, 0, 0, 4]]),
    )]);
    assert_holes(
        &repository.run(&[]),
        text_block_fnl! {
            "src/lib.rs:2:2: a condition that was never true"
            "src/lib.rs:2:6: a region that never ran"
            "src/lib.rs:3: a line that never ran"
        },
    );
}
