//! Culling from the keyboard and toolbar, including changes that move
//! the marked photo in the grid or take it out of the list altogether.

use egui::{Key, Modifiers, Role};
use photo_core::meta::{ColorLabel, Flag, Rating};
use photo_testkit::TempLibrary;

use crate::{Studio, TestResult, active, click_cell, files, id, import, names, selected, settle};

#[test]
fn shift_reverses_auto_advance_for_one_key_and_the_last_photo_stays_put() -> TestResult {
    let library = TempLibrary::new();
    let studio = Studio::new();
    let mut h = studio.app_with(files(&library));
    settle(&mut h)?;
    click_cell(&mut h, "lake.png", Modifiers::NONE)?;
    h.press_key(Key::P, Modifiers::SHIFT)?;
    assert_eq!(
        h.app().engine().summary(id(&h, "lake.png")).unwrap().flag,
        Flag::Picked
    );
    assert_eq!(active(&h).as_deref(), Some("meadow.tif"));
    h.press_key(Key::Num3, Modifiers::NONE)?;
    assert_eq!(active(&h).as_deref(), Some("meadow.tif"), "off by default");
    h.press_key(Key::Num4, Modifiers::SHIFT)?;
    assert_eq!(
        h.app()
            .engine()
            .summary(id(&h, "meadow.tif"))
            .unwrap()
            .rating,
        Rating::new(4)
    );
    assert_eq!(active(&h).as_deref(), Some("dawn.jpg"));
    h.press_key(Key::Num8, Modifiers::SHIFT)?;
    assert_eq!(
        h.app().engine().summary(id(&h, "dawn.jpg")).unwrap().label,
        ColorLabel::Green
    );
    assert_eq!(active(&h).as_deref(), Some("ridge.jpg"));

    h.click(Role::Button, "Auto Advance")?;
    h.press_key(Key::E, Modifiers::NONE)?;
    h.press_key(Key::Z, Modifiers::NONE)?;
    assert_eq!(h.control(Role::Button, "Auto Advance")?.toggled, Some(true));
    h.press_key(Key::X, Modifiers::SHIFT)?;
    assert_eq!(active(&h).as_deref(), Some("ridge.jpg"));
    assert_eq!(
        h.app().engine().summary(id(&h, "ridge.jpg")).unwrap().flag,
        Flag::Rejected
    );
    h.press_key(Key::U, Modifiers::NONE)?;
    assert_eq!(active(&h).as_deref(), Some("harbour.dng"));
    settle(&mut h)?;
    assert_eq!(
        h.app().zoom(),
        photo_ui::Zoom::OneToOne,
        "stay zoomed in on the next frame"
    );
    h.press_key(Key::CloseBracket, Modifiers::NONE)?;
    h.press_key(Key::OpenBracket, Modifiers::NONE)?;
    assert_eq!(
        active(&h).as_deref(),
        Some("harbour.dng"),
        "nudge repeatedly"
    );
    h.press_key(Key::Num0, Modifiers::NONE)?;
    assert_eq!(
        active(&h).as_deref(),
        Some("fireworks.jpg"),
        "accepting an unchanged rating also advances"
    );
    h.press_key(Key::Num9, Modifiers::NONE)?;
    assert_eq!(active(&h).as_deref(), Some("fireworks.jpg"), "no wrap");
    h.press_key(Key::Z, Modifiers::COMMAND)?;
    assert_eq!(
        h.app()
            .engine()
            .summary(id(&h, "fireworks.jpg"))
            .unwrap()
            .label,
        ColorLabel::None
    );
    Ok(())
}

#[test]
fn the_toolbar_follows_the_original_neighbour_despite_sorting_and_filtering() -> TestResult {
    let library = TempLibrary::new();
    let studio = Studio::new();
    let mut h = studio.app_with(files(&library));
    settle(&mut h)?;
    h.click(Role::ComboBox, "Sort order")?;
    h.click(Role::Button, "Rating")?;
    let before = names(&h);
    click_cell(&mut h, &before[0], Modifiers::NONE)?;
    h.click(Role::Button, "Auto Advance")?;
    h.click(Role::Button, "Rating 5")?;
    assert_eq!(names(&h).last(), Some(&before[0]), "the marked photo moved");
    assert_eq!(active(&h).as_ref(), Some(&before[1]));
    h.click(Role::Button, "Attribute filter")?;
    h.click(Role::Button, "Show unflagged")?;
    h.click(Role::Button, "Flag pick")?;
    assert!(!names(&h).contains(&before[1]));
    assert_eq!(
        active(&h).as_ref(),
        Some(&before[2]),
        "filtering already moved once"
    );
    h.click(Role::Button, "Label blue")?;
    assert_eq!(active(&h).as_ref(), Some(&before[3]));
    h.click(Role::Button, "Auto Advance")?;
    h.click(Role::Button, "Flag reject")?;
    assert_eq!(
        active(&h).as_ref(),
        Some(&before[4]),
        "the filter still works with Auto Advance off"
    );
    Ok(())
}

#[test]
fn a_grid_batch_other_views_and_text_entry_never_advance() -> TestResult {
    let library = TempLibrary::new();
    let studio = Studio::new();
    let mut h = studio.app_with(files(&library));
    settle(&mut h)?;
    h.click(Role::Button, "Auto Advance")?;
    click_cell(&mut h, "dawn.jpg", Modifiers::NONE)?;
    click_cell(&mut h, "ridge.jpg", Modifiers::COMMAND)?;
    h.press_key(Key::Num5, Modifiers::NONE)?;
    assert_eq!(selected(&h), ["dawn.jpg", "ridge.jpg"]);
    for name in ["dawn.jpg", "ridge.jpg"] {
        assert_eq!(
            h.app().engine().summary(id(&h, name)).unwrap().rating,
            Rating::new(5)
        );
    }
    h.press_key(Key::F, Modifiers::COMMAND)?;
    assert!(h.control(Role::TextInput, "Search text")?.focused);
    h.press_key(Key::P, Modifiers::SHIFT)?;
    assert_eq!(
        h.app().engine().summary(id(&h, "ridge.jpg")).unwrap().flag,
        Flag::Unflagged
    );
    h.click(Role::Button, "No filter")?;
    for view in [Key::N, Key::C, Key::D] {
        h.press_key(view, Modifiers::NONE)?;
        h.press_key(Key::P, Modifiers::SHIFT)?;
        assert_eq!(
            h.app().engine().summary(id(&h, "ridge.jpg")).unwrap().flag,
            Flag::Unflagged,
            "{view:?}"
        );
        h.press_key(Key::Num6, Modifiers::NONE)?;
        assert_eq!(active(&h).as_deref(), Some("ridge.jpg"), "{view:?}");
        assert_eq!(h.count(Role::Button, "Auto Advance"), 0);
    }
    Ok(())
}

#[test]
fn a_refused_mark_never_advances() -> TestResult {
    let library = TempLibrary::new();
    let studio = Studio::new();
    import(&mut studio.options.open_engine()?, files(&library));
    let path = &studio.options.catalog_path;
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(path, permissions)?;
    if std::fs::OpenOptions::new().write(true).open(path).is_ok() {
        eprintln!("skipped: this user can write a read-only file");
        return Ok(());
    }
    let mut h = studio.app();
    settle(&mut h)?;
    click_cell(&mut h, "dawn.jpg", Modifiers::NONE)?;
    h.press_key(Key::P, Modifiers::SHIFT)?;
    assert!(
        h.app()
            .toasts()
            .any(|text| text.contains("Could not change the flag"))
    );
    assert_eq!(active(&h).as_deref(), Some("dawn.jpg"));
    assert_eq!(
        h.app().engine().summary(id(&h, "dawn.jpg")).unwrap().flag,
        Flag::Unflagged
    );
    Ok(())
}
