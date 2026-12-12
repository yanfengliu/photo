//! Automatic adjustments are measured one photo at a time but only
//! committed when the last measurement arrives.

use super::{PATIENCE, engine_with, jpegs, next_event};
use crate::commands::Target;
use photo_core::develop::Adj;

#[test]
fn a_source_replaced_while_auto_denoise_finishes_its_batch_gets_no_edit() {
    let (dir, files) = jpegs(2, 96, 64);
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let target = || Target::Photos(ids.clone());
    engine
        .quick_adjust(target(), Adj::NoiseLuminance, 100.0)
        .unwrap();
    engine
        .quick_adjust(target(), Adj::NoiseColor, 100.0)
        .unwrap();
    assert!(engine.wait_idle(PATIENCE));
    let [first, second] = [ids[0], ids[1]];
    let before = [first, second].map(|id| engine.develop_settings(id).unwrap());
    let steps = [first, second].map(|id| engine.history(id).unwrap().len());
    engine.quick_auto_denoise(target()).unwrap();
    let one = next_event(&engine);
    let two = next_event(&engine);
    engine.handle(one);
    assert_eq!(engine.develop_settings(first).unwrap(), before[0]);
    let replacement = photo_testkit::write_jpeg(dir.path(), "replacement.jpg", 240, 160);
    std::fs::copy(replacement, &files[0]).unwrap();
    engine.handle(two);
    assert!(engine.wait_idle(PATIENCE));
    assert_eq!(engine.history(first).unwrap().len(), steps[0]);
    assert_eq!(engine.develop_settings(first).unwrap(), before[0]);
    assert_eq!(engine.history(second).unwrap().len(), steps[1] + 1);
    assert_ne!(engine.develop_settings(second).unwrap(), before[1]);
    assert_eq!(engine.undo_label(), Some("Quick Develop: Auto Denoise"));
    engine.undo().unwrap();
    assert_eq!(
        [first, second].map(|id| engine.develop_settings(id).unwrap()),
        before
    );
}
