//! Changing what photos are marked with: ratings, flags, labels, text,
//! orientation, virtual copies and removal. Every change is one catalog
//! write for the whole target, is undoable per photo, and confirms itself
//! with a toast.

use photo_catalog::{PhotoRecord, TextField};
use photo_core::develop::Turn;
use photo_core::meta::{ColorLabel, Flag, PhotoId, Rating};

use crate::commands::Target;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::undo::{Command, Presence, Values};

/// A direct choice of rating, flag or colour label when culling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Give every target photo this rating.
    Rating(Rating),
    /// Give every target photo this flag.
    Flag(Flag),
    /// Give every target photo this colour label.
    Label(ColorLabel),
    /// Apply this label, clearing it on photos that already have it.
    ToggleLabel(ColorLabel),
}

impl Engine {
    /// Mark the target and optionally advance from a single photo to its
    /// next neighbour. Advancing applies to the active photo or a one-photo
    /// selection, never to an explicit list or batch. A confirmed mark
    /// advances even if its value was unchanged. A refused one never does.
    pub fn mark(&mut self, target: Target, mark: Mark, advance: bool) -> Result<(), EngineError> {
        // Save the next id before the mark can reorder the list or filter
        // the photo out. If filtering already selected that neighbour, this
        // keeps it there. At the end, leave the normal selection in place.
        let single = target == Target::Active
            || (target == Target::Selected && self.selection().selected().len() == 1);
        let next = if advance && single {
            self.active_photo()
                .and_then(|photo| self.index_of(photo))
                .and_then(|index| self.photos().get(index + 1))
                .map(|photo| photo.id)
        } else {
            None
        };
        match mark {
            Mark::Rating(rating) => self.set_rating(target, rating)?,
            Mark::Flag(flag) => self.set_flag(target, flag)?,
            Mark::Label(label) => self.set_label(target, label)?,
            Mark::ToggleLabel(label) => self.toggle_label(target, label)?,
        }
        if let Some(next) = next {
            self.select_only(next);
        }
        Ok(())
    }

    fn records(&self, target: &Target) -> Result<Vec<PhotoRecord>, EngineError> {
        let photos = self.resolve(target);
        if photos.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.catalog.photos(&photos)?)
    }

    /// Give every target photo this rating ("Set Rating to 3").
    pub fn set_rating(&mut self, target: Target, rating: Rating) -> Result<(), EngineError> {
        self.change_ratings(
            &target,
            |_| rating,
            |_| format!("Set Rating to {}", rating.stars()),
        )
    }

    /// One star more for every target photo, five at most.
    pub fn increase_rating(&mut self, target: Target) -> Result<(), EngineError> {
        self.change_ratings(&target, Rating::increased, |single| match single {
            Some(rating) => format!("Set Rating to {}", rating.stars()),
            None => "Increase Rating".to_string(),
        })
    }

    /// One star fewer for every target photo, none at least.
    pub fn decrease_rating(&mut self, target: Target) -> Result<(), EngineError> {
        self.change_ratings(&target, Rating::decreased, |single| match single {
            Some(rating) => format!("Set Rating to {}", rating.stars()),
            None => "Decrease Rating".to_string(),
        })
    }

    /// Rate each target photo `next(its rating)`. `label` gets the one new
    /// rating when the target is a single photo.
    fn change_ratings(
        &mut self,
        target: &Target,
        next: impl Fn(Rating) -> Rating,
        label: impl FnOnce(Option<Rating>) -> String,
    ) -> Result<(), EngineError> {
        let records = self.records(target)?;
        if records.is_empty() {
            return Ok(());
        }
        let single = match records.as_slice() {
            [only] => Some(next(only.rating)),
            _ => None,
        };
        let values = Values::changes(records.iter().map(|r| (r.id, r.rating, next(r.rating))));
        self.apply_and_record(label(single), values.map(Command::Ratings))
    }

    /// Flag every target photo ("Flag as Pick").
    pub fn set_flag(&mut self, target: Target, flag: Flag) -> Result<(), EngineError> {
        let records = self.records(&target)?;
        if records.is_empty() {
            return Ok(());
        }
        let label = match flag {
            Flag::Picked => "Flag as Pick",
            Flag::Rejected => "Flag as Rejected",
            Flag::Unflagged => "Unflag",
        };
        let values = Values::changes(records.iter().map(|r| (r.id, r.flag, flag)));
        self.apply_and_record(label.to_string(), values.map(Command::Flags))
    }

    /// Give every target photo this colour label, except that a photo that
    /// already has it loses it. [`ColorLabel::None`] clears every label.
    pub fn toggle_label(&mut self, target: Target, label: ColorLabel) -> Result<(), EngineError> {
        let records = self.records(&target)?;
        if records.is_empty() {
            return Ok(());
        }
        let next = |current: ColorLabel| {
            if current == label {
                ColorLabel::None
            } else {
                label
            }
        };
        let values = Values::changes(records.iter().map(|r| (r.id, r.label, next(r.label))));
        let cleared = records.iter().all(|r| next(r.label) == ColorLabel::None);
        let message = if cleared {
            "Clear Color Label".to_string()
        } else {
            format!("Set Color Label to {}", label.name())
        };
        self.apply_and_record(message, values.map(Command::Labels))
    }

    /// Give every target photo this colour label, whatever label each had;
    /// [`ColorLabel::None`] clears them.
    pub fn set_label(&mut self, target: Target, label: ColorLabel) -> Result<(), EngineError> {
        let records = self.records(&target)?;
        if records.is_empty() {
            return Ok(());
        }
        let values = Values::changes(records.iter().map(|r| (r.id, r.label, label)));
        let message = if label == ColorLabel::None {
            "Clear Color Label".to_string()
        } else {
            format!("Set Color Label to {}", label.name())
        };
        self.apply_and_record(message, values.map(Command::Labels))
    }

    /// Set one text field of every target photo.
    pub fn set_text(
        &mut self,
        target: Target,
        field: TextField,
        text: &str,
    ) -> Result<(), EngineError> {
        let records = self.records(&target)?;
        if records.is_empty() {
            return Ok(());
        }
        let current = |record: &PhotoRecord| match field {
            TextField::Title => record.title.clone(),
            TextField::Caption => record.caption.clone(),
            TextField::Creator => record.creator.clone(),
            TextField::Copyright => record.copyright.clone(),
        };
        let values = Values::changes(records.iter().map(|r| (r.id, current(r), text.to_string())));
        let name = match field {
            TextField::Title => "Title",
            TextField::Caption => "Caption",
            TextField::Creator => "Creator",
            TextField::Copyright => "Copyright",
        };
        self.apply_and_record(
            format!("Set {name}"),
            values.map(|v| Command::Text(field, v)),
        )
    }

    /// Turn every target photo a quarter turn counter-clockwise.
    pub fn rotate_left(&mut self, target: Target) -> Result<(), EngineError> {
        self.turn(&target, "Rotate Left", Turn::Left)
    }

    /// Turn every target photo a quarter turn clockwise.
    pub fn rotate_right(&mut self, target: Target) -> Result<(), EngineError> {
        self.turn(&target, "Rotate Right", Turn::Right)
    }

    /// Mirror every target photo left to right, as it is seen now.
    pub fn flip_horizontal(&mut self, target: Target) -> Result<(), EngineError> {
        self.turn(&target, "Flip Horizontal", Turn::FlipHorizontal)
    }

    /// Mirror every target photo top to bottom, as it is seen now.
    pub fn flip_vertical(&mut self, target: Target) -> Result<(), EngineError> {
        self.turn(&target, "Flip Vertical", Turn::FlipVertical)
    }

    /// Turn each photo as it is seen: the picture afterwards is the picture
    /// before, turned, whatever crop the photo has. One develop edit per
    /// photo with a history step, in one catalog write. Photos whose
    /// settings were saved by a newer version are left alone.
    ///
    /// The turning itself is [`DevelopSettings::turn`], which takes the
    /// crop along with the orientation. Nothing here sets an orientation
    /// by itself: the crop is stored in the frame as it is seen, so it
    /// would stay behind on other content.
    ///
    /// [`DevelopSettings::turn`]: photo_core::develop::DevelopSettings::turn
    fn turn(&mut self, target: &Target, label: &str, turn: Turn) -> Result<(), EngineError> {
        let photos = self.resolve(target);
        if photos.is_empty() {
            return Ok(());
        }
        let editable = self.editable_settings(&photos)?;
        self.write_develop(label, editable, |_, current, _| {
            let mut turned = current.clone();
            turned.turn(turn);
            turned
        })
    }

    /// Make a virtual copy of every target photo and select the copies.
    /// Returns the new photos' ids.
    ///
    /// A copy is made of what is seen. An edit still open in Develop on a
    /// photo being copied is committed first, so the copy has it and the
    /// original's history has the step; an edit of a photo that is not
    /// being copied is left open.
    pub fn create_virtual_copies(&mut self, target: Target) -> Result<Vec<PhotoId>, EngineError> {
        let sources = self.resolve(&target);
        if self
            .develop
            .as_ref()
            .is_some_and(|session| sources.contains(&session.photo))
        {
            self.commit_edit()?;
        }
        let mut created = Vec::with_capacity(sources.len());
        // The catalog makes one copy per call.
        for source in &sources {
            match self.catalog.create_virtual_copy(*source) {
                Ok(copy) => created.push(copy),
                Err(error) => {
                    if !created.is_empty()
                        && let Err(undo) = self.catalog.remove_photos(&created)
                    {
                        log::error!("could not take back the copies already made: {undo}");
                    }
                    return Err(error.into());
                }
            }
        }
        if created.is_empty() {
            return Ok(created);
        }
        let label = match created.len() {
            1 => "Create Virtual Copy".to_string(),
            count => format!("Create {count} Virtual Copies"),
        };
        self.record(label, Command::Copies(Presence::Present(created.clone())));
        self.selection
            .set(&self.browser, &created, created.first().copied());
        Ok(created)
    }

    /// Remove every target photo (and the virtual copies of any master
    /// among them) from the catalog. The files are not touched; undo brings
    /// everything back under the same ids.
    ///
    /// Undo brings a photo back as it was saved. So when the photo open in
    /// Develop is among those removed, an edit of it that is still open is
    /// committed first: what comes back is what the user was looking at.
    /// An edit of a photo that stays is left open.
    pub fn remove_from_catalog(&mut self, target: Target) -> Result<(), EngineError> {
        let photos = self.resolve(&target);
        if photos.is_empty() {
            return Ok(());
        }
        if self.open_photo_goes_with(&photos) {
            self.commit_edit()?;
        }
        let removed = self.catalog.remove_photos(&photos)?;
        let label = match removed.photo_ids().len() {
            1 => "Remove Photo from Catalog".to_string(),
            count => format!("Remove {count} Photos from Catalog"),
        };
        self.record(
            label,
            Command::Removal(Presence::Removed(Box::new(removed))),
        );
        Ok(())
    }

    /// Whether the photo open in Develop leaves the catalog when `photos`
    /// do: it is one of them, or a virtual copy of one, which goes where
    /// its master goes.
    fn open_photo_goes_with(&self, photos: &[PhotoId]) -> bool {
        let Some(open) = self.develop.as_ref().map(|session| session.photo) else {
            return false;
        };
        photos.contains(&open)
            || self.catalog.photo(open).is_ok_and(|record| {
                record
                    .master_id
                    .is_some_and(|master| photos.contains(&master))
            })
    }
}
