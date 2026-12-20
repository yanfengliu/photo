//! Overlap JPEG encoding with rendering the next strip. Rendering stays
//! on the calling thread so a caller in a Rayon pool never waits for a
//! worker that needs the same pool.

use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;

use photo_develop::CancelToken;

use crate::item::ExportError;
use crate::strips::StripSource;

/// The encoder reads contiguous block rows, top to bottom. Handing off a
/// strip transfers ownership, with no queue of rendered strips.
pub(super) struct Incoming {
    size: (u32, u32),
    step: u32,
    receiver: Receiver<(u32, Result<Vec<u16>, ExportError>)>,
}

impl StripSource for Incoming {
    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn strip_rows(&self) -> u32 {
        self.step
    }

    fn rows(&mut self, first: u32, count: u32) -> Result<Vec<u16>, ExportError> {
        let (start, pixels) = self.receiver.recv().map_err(|_| ExportError::Cancelled)?;
        if start != first || count != self.step.min(self.size.1 - start) {
            return Err(ExportError::Unsupported(
                "unexpected JPEG strip order".into(),
            ));
        }
        pixels
    }
}

/// None means no thread was started and the caller can encode inline.
pub(super) fn run(
    source: &mut impl StripSource,
    cancel: &CancelToken,
    encode: impl FnOnce(&mut Incoming) -> Result<(), ExportError> + Send,
) -> Option<Result<(), ExportError>> {
    let size = source.size();
    let step = source.strip_rows();
    if size.1 <= step {
        return None;
    }
    thread::scope(|scope| {
        let (send, receiver) = sync_channel(0);
        let mut input = Incoming {
            size,
            step,
            receiver,
        };
        let worker = thread::Builder::new()
            .name("jpeg".into())
            .spawn_scoped(scope, move || encode(&mut input))
            .ok()?;

        for (first, count) in super::strips(source) {
            if cancel.is_cancelled() || worker.is_finished() {
                break;
            }
            let strip = source.rows(first, count);
            let failed = strip.is_err();
            // A failed writer drops its receiver, unblocking a pending send.
            // Forward a render failure once, preserving the original error.
            if send.send((first, strip)).is_err() || failed {
                break;
            }
        }
        drop(send);
        Some(
            worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        )
    })
}
