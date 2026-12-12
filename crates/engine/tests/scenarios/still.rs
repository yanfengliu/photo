//! Still renders, as the automation harness asks for them through a shared
//! reference to the engine.

use std::path::Path;

use photo_core::colorimetry::RgbSpace;
use photo_core::develop::{Adj, DevelopSettings};
use photo_core::image::{Rgb16Image, Rgba8Image};
use photo_core::meta::{FileKind, PhotoId};
use photo_develop::{CancelToken, Quality, RenderRequest, Renderer, Source};
use photo_engine::{
    BitDepth, CanvasView, EngineError, ExportOutcome, ExportSettings, Folder, Format, Location,
    StillSettings, Target,
};

use crate::common::{Studio, open_rendered};

/// The pipeline's own render of `file` with `settings`, at full size or
/// fitted inside a square of `edge`.
fn direct(file: &Path, settings: &DevelopSettings, edge: Option<u32>) -> (Rgba8Image, Rgb16Image) {
    let source = Source::new(photo_decode::decode(file).unwrap().image);
    let (width, height) = photo_develop::output_size(&source, settings);
    let (box_width, box_height) = edge.map_or((width, height), |edge| (edge, edge));
    let request = RenderRequest {
        source: &source,
        settings,
        view: photo_develop::fit_view(&source, settings, box_width, box_height),
        quality: Quality::Full,
        space: RgbSpace::Srgb,
    };
    let cancel = CancelToken::new();
    let rgba = Renderer::new().render_rgba8(&request, &cancel).unwrap();
    let rgb16 = Renderer::new().render_rgb16(&request, &cancel).unwrap();
    (rgba, rgb16)
}

#[test]
fn raw_brilliance_detail_and_optics_survive_reopen_and_export_at_sixteen_bits() {
    let dir = tempfile::tempdir().unwrap();
    let file = photo_testkit::write_dng(dir.path(), "capture.dng", 480, 320);
    let original = std::fs::read(&file).unwrap();
    let mut studio = Studio::new();
    studio.import(vec![file.clone()]);
    let photo = studio.ids()[0];
    let canvas = CanvasView::Fit {
        width: 480,
        height: 320,
    };
    open_rendered(&mut studio, photo, canvas);
    for (adj, value) in [
        (Adj::Exposure, -0.65),
        (Adj::Brilliance, 42.0),
        (Adj::Contrast, 15.0),
        (Adj::Shadows, 37.0),
        (Adj::Highlights, -57.0),
        (Adj::Whites, -23.0),
        (Adj::Blacks, -13.0),
        (Adj::Vibrance, 24.0),
        (Adj::Saturation, -7.0),
        (Adj::LensDistortion, 36.0),
    ] {
        studio.engine.adjust(adj, value).unwrap();
    }
    studio.engine.commit_edit().unwrap();
    studio.engine.auto_denoise().unwrap();
    let mut settings = studio.engine.develop_settings(photo).unwrap();
    assert_eq!(settings.tone.brilliance, 42.0);
    settings.detail.noise_reduction.luminance = 37.0;
    settings.detail.noise_reduction.color = 59.0;
    let geometry = photo_imaging::Geometry::from_settings(480, 320, &settings);
    settings.crop.rect = Some(
        geometry
            .trimmed_crop(&settings.crop)
            .expect("inset for the barrel correction"),
    );
    studio.engine.apply_settings(settings.clone()).unwrap();
    studio.settle();
    let (expected, deep) = direct(&file, &settings, None);
    assert!(deep.width < 480 && deep.height < 320);
    let frame = studio.engine.develop().unwrap().frame().unwrap();
    assert_eq!(frame.version(), studio.engine.develop().unwrap().version());
    assert!((frame.image().width, frame.image().height) == (deep.width, deep.height));
    assert!(
        frame.image().pixels == expected.pixels,
        "full-quality preview differs from current settings"
    );

    let mut studio = studio.reopen();
    assert_eq!(studio.engine.develop_settings(photo).unwrap(), settings);
    let dest = dir.path().join("edited");
    let task = studio
        .engine
        .start_export(
            Target::Photos(vec![photo]),
            ExportSettings {
                location: Location {
                    folder: Folder::Specific(dest.clone()),
                    ..Location::default()
                },
                format: Format::Tiff {
                    depth: BitDepth::Sixteen,
                },
                color_space: RgbSpace::Srgb,
                ..Default::default()
            },
        )
        .unwrap();
    studio.settle();
    let exported = &studio.engine.export_results(task).unwrap()[0];
    let Ok(ExportOutcome::Written {
        path,
        width,
        height,
    }) = &exported.result
    else {
        panic!("{exported:?}")
    };
    assert_eq!(path.parent(), Some(dest.as_path()));
    assert_eq!((*width, *height), (deep.width, deep.height));
    let output = image::open(path).unwrap();
    assert_eq!(output.color(), image::ColorType::Rgb16);
    assert!(
        output.to_rgb16().into_raw() == deep.pixels,
        "export differs from the 16-bit develop render"
    );
    assert!(std::fs::read(&file).unwrap() == original);
    assert!(!file.with_extension("xmp").exists());
}

#[test]
fn a_still_render_matches_the_pipelines_own_render_of_the_same_source_and_settings() {
    let dir = tempfile::tempdir().unwrap();
    let file = photo_testkit::write_png8(dir.path(), "scene.png", 480, 320);
    let mut studio = Studio::new();
    studio.import(vec![file.clone()]);
    let photo = studio.ids()[0];
    let target = || Target::Photos(vec![photo]);
    studio
        .engine
        .quick_adjust(target(), Adj::Exposure, 0.7)
        .unwrap();
    studio.engine.rotate_right(target()).unwrap();
    let edited = studio.engine.develop_settings(photo).unwrap();

    let engine = &studio.engine;
    let full = engine
        .render_photo_rgba8(photo, StillSettings::Current, None)
        .unwrap();
    let (expected, expected_deep) = direct(&file, &edited, None);
    assert_eq!((full.width, full.height), (320, 480), "full size, turned");
    assert_eq!(full.pixels, expected.pixels);
    let deep = engine
        .render_photo_rgb16(photo, StillSettings::Current, None)
        .unwrap();
    assert_eq!((deep.width, deep.height), (320, 480));
    assert_eq!(deep.pixels, expected_deep.pixels);

    let defaults = DevelopSettings::default_for(FileKind::Raster);
    let small = engine
        .render_photo_rgba8(photo, StillSettings::Default, Some(120))
        .unwrap();
    assert_eq!((small.width, small.height), (120, 80), "capped, upright");
    assert_eq!(small.pixels, direct(&file, &defaults, Some(120)).0.pixels);
    assert!(matches!(
        engine.render_photo_rgba8(PhotoId(9999), StillSettings::Current, None),
        Err(EngineError::Catalog(_))
    ));

    studio.engine.open_develop(photo).unwrap();
    studio.engine.adjust(Adj::Contrast, 30.0).unwrap();
    let shown = studio.engine.develop().unwrap().settings().clone();
    assert_ne!(shown, edited, "an edit not yet committed");
    let live = studio
        .engine
        .render_photo_rgba8(photo, StillSettings::Current, Some(200))
        .unwrap();
    assert_eq!(live.pixels, direct(&file, &shown, Some(200)).0.pixels);
}
