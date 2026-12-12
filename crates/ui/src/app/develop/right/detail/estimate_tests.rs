//! Exercise the real Lens Corrections controls with a measured amount.
//! A small synthetic DNG supplies the pixels. Only the proposed slider
//! amount is supplied here, at the normal boundary with source analysis.
use std::time::Duration;

use crate::app::develop::{drafts, tools};
use crate::{AppOptions, PhotoApp, harness::HarnessBuilder, open_in_engine};
use egui::{CentralPanel, Frame, Role, Ui};

const ESTIMATE: &str = "Use camera distortion estimate";
const WAIT: Duration = Duration::from_secs(60);
const WIDTH: f32 = 239.0; // Narrowest column minus the panel margins.

struct LensPanel {
    studio: PhotoApp,
    amount: f32,
}

impl eframe::App for LensPanel {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let mut cx = self.studio.cx();
        let mut editing = tools::editing(&cx).unwrap();
        editing.camera_distortion = Some(self.amount);
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            if tools::active(&cx).is_some() {
                tools::panel(ui, &mut cx, &editing);
            } else {
                super::lens(ui, &mut cx, &editing);
            }
        });
        drafts::pace(&mut cx);
        self.studio.apply_actions(ui.ctx());
    }
}

#[test]
fn camera_estimate_fits_the_narrow_column_and_commits_only_on_request()
-> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let options = AppOptions {
        catalog_path: temp.path().join("test.photocat"),
        previews_dir: temp.path().join("previews"),
        export_dir: temp.path().join("exports"),
    };
    let mut engine = options.open_engine()?;
    let file = photo_testkit::write_dng(temp.path(), "scene.dng", 480, 320);
    let photo = open_in_engine(&mut engine, &file, WAIT)?.photo;
    engine.open_develop(photo)?;
    assert!(engine.wait_idle(WAIT));
    let original = engine.develop_settings(photo)?;
    let before = engine.history(photo)?.len();
    let mut app = HarnessBuilder::new()
        .size([WIDTH, 520.0])
        .build(move |cc| LensPanel {
            studio: PhotoApp::new(cc, engine, options),
            amount: 100.0,
        });
    app.run()?;
    let camera = app.control(Role::Button, ESTIMATE)?;
    let guide = app.control(Role::Button, "Guide distortion")?;
    assert!(!camera.disabled);
    for rect in [camera.rect, guide.rect] {
        assert!(rect.left() >= 0.0 && rect.right() <= WIDTH, "{rect:?}");
    }
    assert!(camera.rect.right() < guide.rect.left());
    if app.count(Role::Label, "Distortion") != 0 {
        let title = app.control(Role::Label, "Distortion")?.rect;
        assert!(
            !title.intersects(camera.rect),
            "{title:?} overlaps {:?}",
            camera.rect
        );
    }
    app.click(Role::Button, ESTIMATE)?;
    let mut first = original.clone();
    first.lens.distortion = 100.0;
    assert_eq!(app.app().studio.engine().develop_settings(photo)?, first);
    assert_eq!(app.app().studio.engine().history(photo)?.len(), before + 1);
    assert!(app.control(Role::Button, ESTIMATE)?.disabled);

    // A different suggestion in the guide is a draft. Discard and
    // accept it in turn to check the two different boundaries.
    app.app_mut().amount = -8.0;
    for finish in ["Discard", "Done"] {
        app.click(Role::Button, "Guide distortion")?;
        app.click(Role::Button, ESTIMATE)?;
        let engine = app.app().studio.engine();
        assert_eq!(engine.develop().unwrap().settings().lens.distortion, -8.0);
        assert_eq!(engine.develop_settings(photo)?, first);
        assert_eq!(engine.history(photo)?.len(), before + 1);
        app.click(Role::Button, finish)?;
        if finish == "Discard" {
            assert_eq!(
                app.app().studio.engine().develop().unwrap().settings(),
                &first
            );
        }
    }
    let mut accepted = original;
    accepted.lens.distortion = -8.0;
    assert_eq!(app.app().studio.engine().develop_settings(photo)?, accepted);
    assert_eq!(app.app().studio.engine().history(photo)?.len(), before + 2);
    Ok(())
}
