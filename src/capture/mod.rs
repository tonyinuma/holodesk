//! Capture interfaces stay on the worker. No HWND or COM pointer is
//! shared with the renderer. One recycled batch bounds memory and queuing.
#[allow(unsafe_code)]
mod wgc;
#[allow(unsafe_code)]
mod window;

use crate::scene::PANELS;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread::{self, JoinHandle},
};
pub use window::catalog;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target {
    handle: isize,
    pid: u32,
    thread: u32,
}

pub type Page = [Option<Target>; PANELS];

#[cfg(test)]
impl Target {
    pub(crate) fn mock(handle: isize) -> Self {
        Self {
            handle,
            pid: 0,
            thread: 0,
        }
    }
}

pub fn page(targets: &[Target], index: usize) -> Page {
    let mut out = [None; PANELS];
    if let Some(items) = targets.chunks(PANELS).nth(index) {
        for (slot, &target) in [1, 0, 2].into_iter().zip(items) {
            out[slot] = Some(target);
        }
    }
    out
}

#[derive(Default)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub changed: bool,
}

impl Frame {
    fn clear(&mut self) {
        *self = Self {
            changed: true,
            ..Default::default()
        };
    }
}

type Batch = [Frame; PANELS];

pub struct Worker {
    request: Option<SyncSender<Batch>>,
    ready: Receiver<Batch>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(gpu: (u32, u32), targets: Page) -> Option<Self> {
        if targets.iter().all(Option::is_none) {
            return None;
        }
        let (request, input) = mpsc::sync_channel::<Batch>(1);
        let (output, ready) = mpsc::sync_channel::<Batch>(1);
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let thread = thread::Builder::new()
            .name("HoloDesk WGC".into())
            .spawn(move || {
                let Ok(device) = wgc::Device::new(gpu) else {
                    return;
                };
                let mut streams = targets.map(|target| {
                    if stop.load(Ordering::Acquire) {
                        return None;
                    }
                    wgc::Stream::open(&device, target?).ok()
                });
                while let Ok(mut batch) = input.recv() {
                    for (stream, frame) in streams.iter_mut().zip(batch.iter_mut()) {
                        if stop.load(Ordering::Acquire) {
                            return;
                        }
                        frame.changed = false;
                        if let Some(active) = stream {
                            if active.poll(&device, frame).is_err() {
                                *stream = None;
                                frame.clear();
                            }
                        }
                    }
                    if output.send(batch).is_err() {
                        return;
                    }
                }
            })
            .ok()?;
        let worker = Self {
            request: Some(request),
            ready,
            stopped,
            thread: Some(thread),
        };
        worker.request.as_ref()?.send(Batch::default()).ok()?;
        Some(worker)
    }

    // At most one request in flight. The renderer copies the bytes before we
    // return the batch to the worker. A disconnected worker invalidates all slots.
    pub fn poll(&self, mut update: impl FnMut(usize, &Frame)) -> Result<(), ()> {
        let batch = match self.ready.try_recv() {
            Ok(batch) => batch,
            Err(mpsc::TryRecvError::Empty) => return Ok(()),
            Err(mpsc::TryRecvError::Disconnected) => return Err(()),
        };
        for (i, frame) in batch.iter().enumerate() {
            if frame.changed {
                update(i, frame);
            }
        }
        self.request.as_ref().ok_or(())?.send(batch).map_err(|_| ())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
        self.request.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_start_in_the_center_and_never_duplicate_windows() {
        let list: Vec<_> = (0..7)
            .map(|handle| Target {
                handle,
                pid: 9,
                thread: 3,
            })
            .collect();
        assert_eq!(
            page(&list, 0),
            [Some(list[1]), Some(list[0]), Some(list[2])]
        );
        assert_eq!(page(&list, 2), [None, Some(list[6]), None]);
        assert_eq!(page(&[], 0), [None; 3]);
        assert_eq!(page(&list, 3), [None; 3]);
    }
}
