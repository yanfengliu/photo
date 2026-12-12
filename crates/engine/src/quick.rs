//! Quick Develop: relative edits to a selection from the Library, each one
//! undoable step. Automatic values need each photo decoded, which happens in
//! the background; the step is recorded when every photo is done.

use std::collections::HashMap;
use std::path::PathBuf;

use photo_core::develop::{Adj, DevelopSettings, Tone, WbPreset, WhiteBalance};
use photo_core::meta::{FileKind, PhotoId};
use photo_develop::Source;

use crate::commands::Target;
use crate::engine::{Engine, JobFailure};
use crate::error::EngineError;
use crate::jobs::Lane;
use crate::stamp::Stamp;
use crate::tasks::{TaskId, TaskKind, TaskState};

/// What an automatic Quick Develop run computes for each photo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Auto {
    Tone,
    WhiteBalance,
    Denoise,
}

impl Auto {
    fn label(self) -> &'static str {
        match self {
            Self::Tone => "Quick Develop: Auto Tone",
            Self::Denoise => "Quick Develop: Auto Denoise",
            Self::WhiteBalance => "Quick Develop: White Balance Auto",
        }
    }

    fn activity(self) -> &'static str {
        match self {
            Self::Tone => "Adjusting tone",
            Self::WhiteBalance => "Balancing colour",
            Self::Denoise => "Measuring noise",
        }
    }

    fn measure(self, source: &Source, settings: &DevelopSettings) -> Measured {
        match self {
            Self::Tone => Measured::Tone(photo_develop::auto_tone(source, settings)),
            Self::WhiteBalance => Measured::Balance(photo_develop::auto_white_balance(source)),
            Self::Denoise => {
                let noise = photo_develop::auto_denoise(source, settings);
                Measured::Noise {
                    input: NoiseInput::of(settings),
                    luminance: noise.luminance,
                    color: noise.color,
                }
            }
        }
    }
}

/// Inputs which invalidate a measurement or indicate the photographer
/// has already set the amounts manually since it was requested.
#[derive(PartialEq)]
struct NoiseInput {
    balance: WhiteBalance,
    vignetting: f32,
    midpoint: f32,
    luminance: f32,
    color: f32,
}

impl NoiseInput {
    fn of(settings: &DevelopSettings) -> Self {
        let noise = settings.detail.noise_reduction;
        Self {
            balance: settings.white_balance,
            vignetting: settings.lens.vignetting,
            midpoint: settings.lens.vignetting_midpoint,
            luminance: noise.luminance,
            color: noise.color,
        }
    }
}

/// Keep the measured values only, without holding a selection's copies
/// of every brush stroke and mask while the other jobs finish.
enum Measured {
    Tone(Tone),
    Balance(WhiteBalance),
    Noise {
        input: NoiseInput,
        luminance: f32,
        color: f32,
    },
}

impl Measured {
    fn apply(&self, current: &mut DevelopSettings) {
        match self {
            // Keep the contrast the photo has now.
            Self::Tone(tone) => {
                current.tone = Tone {
                    contrast: current.tone.contrast,
                    brilliance: current.tone.brilliance,
                    ..*tone
                }
            }
            Self::Balance(balance) => current.white_balance = *balance,
            Self::Noise {
                input,
                luminance,
                color,
            } => {
                if NoiseInput::of(current) == *input {
                    current.detail.noise_reduction.luminance = *luminance;
                    current.detail.noise_reduction.color = *color;
                }
            }
        }
    }
}

/// Keep the identity of the pixels measured until the last photo has
/// finished. An early result may wait minutes for the rest of the batch.
struct Measurement {
    path: PathBuf,
    stamp: Stamp,
    value: Measured,
}

/// An automatic run waiting for its photos.
pub(crate) struct AutoRun {
    auto: Auto,
    photos: Vec<PhotoId>,
    computed: HashMap<PhotoId, Measurement>,
}

impl Engine {
    /// Move one adjustment of every target photo by `delta` from where it
    /// is (exposure by a third of a stop, contrast by a step...), held to
    /// the slider's range. Temperature and tint move a raster file's
    /// relative balance; a RAW photo with its as-shot balance is left alone
    /// for them, since its as-shot values are only known once decoded.
    pub fn quick_adjust(
        &mut self,
        target: Target,
        adj: Adj,
        delta: f32,
    ) -> Result<(), EngineError> {
        let photos = self.resolve(&target);
        let editable = self.editable_settings(&photos)?;
        let spec = adj.spec();
        let label = format!("Quick Develop: {} {}", spec.label, spec.format(delta));
        self.write_develop(&label, editable, |_, current, kind| {
            let mut next = current.clone();
            if matches!(adj, Adj::Temperature | Adj::Tint)
                && next.white_balance.preset != WbPreset::Custom
            {
                if kind == FileKind::Raw && next.white_balance.preset == WbPreset::AsShot {
                    return next;
                }
                let start = if next.white_balance.preset == WbPreset::AsShot {
                    (0.0, 0.0)
                } else {
                    (next.white_balance.temp, next.white_balance.tint)
                };
                next.white_balance = WhiteBalance {
                    preset: WbPreset::Custom,
                    temp: start.0,
                    tint: start.1,
                };
            }
            let value = adj.get(&next) + delta;
            adj.set(&mut next, adj.spec_for(kind).clamp(value));
            next
        })
    }

    /// Give every target photo a white balance preset. The illuminant
    /// presets are absolute and only apply to RAW files; raster files keep
    /// their balance for them. `Auto` decodes each photo in the background
    /// and records the step when all are done.
    pub fn quick_white_balance(
        &mut self,
        target: Target,
        preset: WbPreset,
    ) -> Result<(), EngineError> {
        if preset == WbPreset::Auto {
            return self.start_auto(&target, Auto::WhiteBalance);
        }
        let photos = self.resolve(&target);
        let editable = self.editable_settings(&photos)?;
        let label = format!("Quick Develop: White Balance {}", preset.label());
        self.write_develop(&label, editable, |_, current, kind| {
            let mut next = current.clone();
            match (preset, kind, preset.illuminant()) {
                (WbPreset::AsShot, _, _) => next.white_balance = WhiteBalance::default(),
                (_, FileKind::Raw, Some((temp, tint))) => {
                    next.white_balance = WhiteBalance { preset, temp, tint };
                }
                _ => {}
            }
            next
        })
    }

    /// Set every target photo's tone automatically. Each photo is decoded in
    /// the background; the step is recorded when all are done.
    pub fn quick_auto_tone(&mut self, target: Target) -> Result<(), EngineError> {
        self.start_auto(&target, Auto::Tone)
    }

    /// Measure noise separately for each photo. Commit all results at
    /// once when the background task finishes. Cancelling drops all of them.
    pub fn quick_auto_denoise(&mut self, target: Target) -> Result<(), EngineError> {
        self.start_auto(&target, Auto::Denoise)
    }

    fn start_auto(&mut self, target: &Target, auto: Auto) -> Result<(), EngineError> {
        let photos = self.resolve(target);
        let editable = self.editable_settings(&photos)?;
        let mut work = Vec::new();
        for (photo, _, settings) in editable.photos {
            let record = self.catalog.photo(photo)?;
            work.push((photo, record.path, settings));
        }
        if work.is_empty() {
            return Ok(());
        }
        if editable.skipped > 0 {
            self.toasts.error(format!(
                "{} photos were left alone because they were edited with a newer version",
                editable.skipped
            ));
        }
        let (run, token) =
            self.tasks
                .start(TaskKind::AutoDevelop, auto.activity(), work.len() as u64);
        self.autos.insert(
            run,
            AutoRun {
                auto,
                photos: work.iter().map(|(photo, _, _)| *photo).collect(),
                computed: HashMap::new(),
            },
        );
        for (photo, path, settings) in work {
            let sources = self.sources.clone();
            self.submit(
                Lane::Background,
                None,
                Some(token.clone()),
                move |ctx| {
                    let computed = Stamp::read(&path).ok().and_then(|stamp| {
                        let source = sources.decode(&path, stamp).ok()?;
                        if ctx.should_stop() {
                            return None;
                        }
                        let value = auto.measure(&source, &settings);
                        (Stamp::read(&path).ok() == Some(stamp)).then_some(Measurement {
                            path,
                            stamp,
                            value,
                        })
                    });
                    Box::new(move |engine: &mut Engine| engine.auto_done(run, photo, computed))
                },
                move |engine, failure| {
                    if let JobFailure::Panicked(message) = failure {
                        log::error!("automatic settings failed: {message}");
                    }
                    engine.auto_done(run, photo, None)
                },
            );
        }
        Ok(())
    }

    fn auto_done(&mut self, run: TaskId, photo: PhotoId, computed: Option<Measurement>) -> bool {
        let cancelled = self.tasks.is_cancelled(run);
        let Some(task) = self.tasks.get_mut(run) else {
            return false;
        };
        task.done += 1;
        if !cancelled {
            if let Some(result) = computed {
                if let Some(state) = self.autos.get_mut(&run) {
                    state.computed.insert(photo, result);
                }
            } else {
                task.errors += 1;
            }
        }
        if task.done < task.total {
            return true;
        }
        let errors = task.errors;
        let Some(state) = self.autos.remove(&run) else {
            return false;
        };
        if cancelled {
            self.tasks.finish(run, TaskState::Cancelled);
            return true;
        }
        if errors > 0 {
            self.toasts.error(format!(
                "{errors} photos could not be read for automatic settings"
            ));
        }
        let result = self.apply_auto(state);
        let outcome = match result {
            Ok(()) => TaskState::Finished,
            Err(error) => {
                self.toasts
                    .error(format!("Could not apply automatic settings: {error}"));
                TaskState::Failed(error.to_string())
            }
        };
        self.tasks.finish(run, outcome);
        true
    }

    /// A photo opened for editing while the background run was working
    /// may now have a drag in flight. Leave that photo alone so the run
    /// cannot commit half the gesture or overwrite the user's later edit.
    fn apply_auto(&mut self, state: AutoRun) -> Result<(), EngineError> {
        let mut photos = state.photos;
        photos.retain(|photo| state.computed.contains_key(photo));
        if let Some(session) = self.develop().filter(|s| s.is_editing())
            && photos.contains(&session.photo())
        {
            photos.retain(|photo| *photo != session.photo());
            self.toasts
                .info("Skipped the photo currently being adjusted");
        }
        if photos.is_empty() {
            return Ok(());
        }
        // Recheck just before the single catalog write. A file may have
        // moved, disappeared or changed after its worker handed it back.
        let candidates = photos.len();
        photos = self
            .catalog
            .photos(&photos)?
            .into_iter()
            .filter_map(|record| {
                let measured = state.computed.get(&record.id)?;
                (record.path == measured.path
                    && Stamp::read(&record.path).ok() == Some(measured.stamp))
                .then_some(record.id)
            })
            .collect();
        match candidates - photos.len() {
            0 => {}
            1 => self
                .toasts
                .info("Skipped one photo because its source changed"),
            count => self.toasts.info(format!(
                "Skipped {count} photos because their sources changed"
            )),
        }
        if photos.is_empty() {
            return Ok(());
        }
        let editable = self.editable_settings(&photos)?;
        self.write_develop(state.auto.label(), editable, |photo, current, _| {
            let mut next = current.clone();
            if let Some(result) = state.computed.get(&photo) {
                result.value.apply(&mut next);
            }
            next
        })
    }
}
