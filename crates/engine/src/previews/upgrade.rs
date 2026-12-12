//! A RAW edited in an earlier build can have a rendered JPEG with the
//! correct file stamp and edit version, but with obsolete white balance.

use std::fs;

use photo_core::colorimetry::RgbSpace;
use photo_core::develop::{WbPreset, WhiteBalance};
use photo_core::image::Rgba8Image;
use photo_testkit::write_dng;

use super::*;
use crate::stamp::Stamp;
use crate::{EngineConfig, ImportMode, ImportRequest};

const WAIT: Duration = Duration::from_secs(60);

fn open(dir: &Path) -> Engine {
    let mut engine = Engine::open(EngineConfig {
        catalog_path: dir.join("renamed.photocat"),
        previews_dir: dir.join("previews"),
        worker_threads: 2,
        export_dir: dir.join("exports"),
    })
    .unwrap();
    engine.previews.recheck_after = Duration::from_secs(3600);
    engine
}

fn seed(dir: &Path, original: &Path) -> (PhotoId, u64) {
    let mut engine = open(dir);
    let task = engine
        .start_import(ImportRequest {
            files: vec![original.to_owned()],
            mode: ImportMode::Add,
            skip_suspected_duplicates: false,
            keywords: Vec::new(),
            read_sidecars: false,
        })
        .unwrap();
    assert!(engine.wait_idle(WAIT));
    let photo = engine.import_summary(task).unwrap().imported[0];
    engine.open_develop(photo).unwrap();
    assert!(engine.wait_idle(WAIT));
    let mut settings = engine.develop().unwrap().settings().clone();
    settings.white_balance = WhiteBalance {
        preset: WbPreset::Custom,
        temp: 5600.0,
        tint: -11.0,
    };
    engine.apply_settings(settings).unwrap();
    assert!(engine.wait_idle(WAIT));
    let version = engine.summary(photo).unwrap().develop_version;
    drop(engine);
    let pink = Rgba8Image {
        width: 24,
        height: 16,
        space: RgbSpace::Srgb,
        pixels: [255, 0, 208, 255].repeat(24 * 16),
    };
    for size in PreviewSize::ALL {
        let root = dir.join("previews");
        let file = disk::file_path(&root, photo, size, version);
        let old = disk::Header {
            size,
            version,
            origin: PreviewOrigin::Rendered,
            source: Stamp::read(original).unwrap(),
            histogram: (size == PreviewSize::Standard).then(|| photo_imaging::histogram(&pink)),
        };
        disk::write(&file, &old, &pink).unwrap();
    }
    (photo, version)
}

#[test]
fn a_drive_disconnecting_during_inspection_keeps_the_offline_preview() {
    let dir = tempfile::tempdir().unwrap();
    let original = write_dng(dir.path(), "camera.ArW", 192, 128);
    let (photo, _) = seed(dir.path(), &original);
    let mut engine = open(dir.path());
    let rect = photo_core::geom::Rect::from_size(64.0, 48.0);
    engine.loupe_detail(photo, rect);
    assert!(engine.wait_idle(WAIT));
    assert!(matches!(
        engine.loupe_detail(photo, rect),
        LoupeDetail::Ready(_)
    ));

    let away = dir.path().join("away");
    fs::rename(&original, &away).unwrap();
    engine.thumbnail(photo);
    assert!(engine.wait_idle(WAIT));
    for _ in 0..3 {
        let shown = engine.thumbnail(photo);
        assert_eq!(
            shown
                .ready()
                .expect("keep the offline fallback")
                .image()
                .width,
            24
        );
        assert!(engine.is_idle(), "a held loupe must not loop on the cache");
    }

    // A new tile from the reconnected original supersedes that fallback.
    fs::rename(&away, &original).unwrap();
    engine.clear_loupe();
    engine.loupe_detail(photo, rect);
    assert!(engine.wait_idle(WAIT));
    assert!(matches!(engine.thumbnail(photo), PreviewState::Pending));
    assert!(engine.wait_idle(WAIT));
    assert_eq!(engine.thumbnail(photo).ready().unwrap().image().width, 192);
}

#[test]
fn obsolete_raw_balance_is_rebuilt_online_and_stays_available_offline() {
    for load_offline in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        // Exercise the RAW cache contract with a synthetic camera and
        // mixed-case Sony extension. No proprietary fixture is needed.
        let original = write_dng(dir.path(), "camera.ArW", 192, 128);
        let (photo, version) = seed(dir.path(), &original);
        let mut engine = open(dir.path());
        if load_offline {
            let away = dir.path().join("away");
            fs::rename(&original, &away).unwrap();
            for size in PreviewSize::ALL {
                engine.preview(photo, size);
                assert!(engine.wait_idle(WAIT));
                assert_eq!(
                    engine.preview(photo, size).ready().unwrap().image().width,
                    24
                );
            }
            assert!(engine.summary(photo).unwrap().missing);
            fs::rename(&away, &original).unwrap();
            engine.previews.recheck_after = Duration::ZERO;
            for size in PreviewSize::ALL {
                engine.preview(photo, size);
            }
            assert!(engine.wait_idle(WAIT));
            engine.previews.recheck_after = Duration::from_secs(3600);
        }
        for size in PreviewSize::ALL {
            assert!(matches!(engine.preview(photo, size), PreviewState::Pending));
            assert!(engine.wait_idle(WAIT));
            let fresh = engine.preview(photo, size).ready().cloned().unwrap();
            assert_eq!(fresh.image().width, 192, "{size:?}");
            assert_eq!(fresh.version(), version);
            if size == PreviewSize::Standard {
                assert_eq!(fresh.histogram().unwrap().pixel_count(), 192 * 128);
            }
        }
        assert!(!engine.summary(photo).unwrap().missing);
        drop(engine);
        // A second online open must be a cache hit. Backdate the files
        // so even a byte-identical rewrite can be distinguished on disk.
        let mut again = open(dir.path());
        let past = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
        for size in PreviewSize::ALL {
            let replacement =
                disk::balanced_path(&dir.path().join("previews"), photo, size, version);
            fs::File::options()
                .write(true)
                .open(&replacement)
                .unwrap()
                .set_modified(past)
                .unwrap();
            again.preview(photo, size);
            assert!(again.wait_idle(WAIT));
            assert_eq!(
                again.preview(photo, size).ready().unwrap().image().width,
                192
            );
            assert_eq!(fs::metadata(replacement).unwrap().modified().unwrap(), past);
        }
        drop(again);
        // Once refreshed, prefer the replacement even without the source.
        fs::rename(&original, dir.path().join("away")).unwrap();
        let mut offline = open(dir.path());
        for size in PreviewSize::ALL {
            offline.preview(photo, size);
            assert!(offline.wait_idle(WAIT));
            assert_eq!(
                offline.preview(photo, size).ready().unwrap().image().width,
                192
            );
        }
    }
}
