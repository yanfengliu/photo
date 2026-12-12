//! Refresh the fields derived from the file without touching the
//! photographer's metadata, edit history, or relationships.

use std::path::Path;

use photo_core::meta::{PhotoId, PhotoMetadata};
use rusqlite::{Connection, named_params};

use super::{master_at_path, sync_copies};
use crate::catalog::Catalog;
use crate::codec::to_i64;
use crate::error::Result;
use crate::paths;

fn family(conn: &Connection, master: PhotoId) -> Result<Vec<PhotoId>> {
    let mut statement =
        conn.prepare_cached("SELECT id FROM photos WHERE id = ?1 OR master_id = ?1")?;
    Ok(statement
        .query_map([master.0], |row| row.get(0).map(PhotoId))?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}

impl Catalog {
    /// The master and all its virtual copies, including any not in the
    /// current view. All of them share the same file and missing state.
    pub fn file_photo_ids(&self, master: PhotoId) -> Result<Vec<PhotoId>> {
        family(&self.conn, master)
    }

    /// Record the file now at `path` for its master and every virtual copy.
    /// Return the affected IDs, or none if `master` no longer owns that
    /// path. A source change is independent of the edits on each photo.
    pub fn refresh_file_details(
        &mut self,
        master: PhotoId,
        path: &Path,
        bytes: u64,
        modified: i64,
        metadata: &PhotoMetadata,
    ) -> Result<Vec<PhotoId>> {
        let path = paths::text(path)?;
        self.write(|tx, _| {
            if master_at_path(tx, &path)? != Some(master.0) {
                return Ok(Vec::new());
            }
            let PhotoMetadata {
                width,
                height,
                capture_time,
                camera_make,
                camera_model,
                lens,
                focal_length_mm,
                focal_length_35mm,
                aperture,
                shutter_seconds,
                iso,
                exposure_bias_ev,
                flash_fired,
                gps,
                artist,
                copyright,
            } = metadata;
            tx.execute(
                "UPDATE photos SET file_size = :size, file_mtime = :modified, missing = 0,
                 width = :width, height = :height, capture_time = :capture,
                 camera_make = :make, camera_model = :model, camera = :camera, lens = :lens,
                 focal_length = :focal, focal_length_35 = :equivalent, aperture = :aperture,
                 shutter = :shutter, iso = :iso, exposure_bias = :bias, flash = :flash,
                 gps_latitude = :latitude, gps_longitude = :longitude, gps_altitude = :altitude,
                 artist = :artist, file_copyright = :rights WHERE id = :id",
                named_params! {
                    ":id": master.0,
                    ":size": to_i64(bytes),
                    ":modified": modified,
                    ":width": width,
                    ":height": height,
                    ":capture": capture_time.map(|time| time.to_string()),
                    ":make": camera_make,
                    ":model": camera_model,
                    ":camera": metadata.camera_name(),
                    ":lens": lens,
                    ":focal": focal_length_mm,
                    ":equivalent": focal_length_35mm,
                    ":aperture": aperture,
                    ":shutter": shutter_seconds,
                    ":iso": iso,
                    ":bias": exposure_bias_ev,
                    ":flash": flash_fired,
                    ":latitude": gps.map(|p| p.latitude),
                    ":longitude": gps.map(|p| p.longitude),
                    ":altitude": gps.and_then(|p| p.altitude_m),
                    ":artist": artist,
                    ":rights": copyright,
                },
            )?;
            sync_copies(tx, master.0)?;
            family(tx, master)
        })
    }
}
