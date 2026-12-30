//! USB camera support. All camera work runs on one dedicated thread. The UI sends commands and
//! reads events over channels, so the window never waits for the camera.

use std::thread::{self, JoinHandle};

use crossbeam_channel::{bounded, unbounded, Receiver, Sender, TryRecvError};
use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{ApiBackend, CameraIndex, RequestedFormat, RequestedFormatType};
use nokhwa::Camera;

use crate::error::AppError;

/// A camera found during enumeration.
#[derive(Debug, Clone)]
pub struct CameraEntry {
    pub index: CameraIndex,
    pub name: String,
}

/// One decoded RGB frame. `rgb` holds `width * height * 3` bytes.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// Messages from the UI to the camera thread.
pub enum CameraCommand {
    Start { index: CameraIndex, name: String },
    Stop,
    Capture,
    Shutdown,
}

/// Messages from the camera thread to the UI.
pub enum CameraEvent {
    Started { name: String, width: u32, height: u32 },
    Frame(Frame),
    Captured(Frame),
    Stopped,
    Error(String),
}

/// Lists cameras visible to the operating system (Media Foundation on Windows).
pub fn list_cameras() -> Result<Vec<CameraEntry>, AppError> {
    let infos = nokhwa::query(ApiBackend::Auto).map_err(|e| AppError::Camera(e.to_string()))?;
    Ok(infos
        .iter()
        .map(|info| CameraEntry {
            index: info.index().clone(),
            name: info.human_name(),
        })
        .collect())
}

/// Handle owned by the UI. Dropping it stops the camera and joins the thread.
pub struct CameraWorker {
    commands: Sender<CameraCommand>,
    events: Receiver<CameraEvent>,
    thread: Option<JoinHandle<()>>,
}

impl CameraWorker {
    pub fn spawn() -> Self {
        let (command_tx, command_rx) = unbounded();
        // Small bound: if the UI falls behind, preview frames are dropped instead of piling up in memory.
        let (event_tx, event_rx) = bounded(4);
        let thread = thread::Builder::new()
            .name("camera".into())
            .spawn(move || run(command_rx, event_tx))
            .ok();
        Self {
            commands: command_tx,
            events: event_rx,
            thread,
        }
    }

    pub fn send(&self, command: CameraCommand) {
        // Fails only if the thread has already exited, which the UI reports through status.
        let _ = self.commands.send(command);
    }

    /// Returns all events that have arrived since the last call. Never blocks.
    pub fn drain_events(&self) -> Vec<CameraEvent> {
        self.events.try_iter().collect()
    }
}

impl Drop for CameraWorker {
    fn drop(&mut self) {
        let _ = self.commands.send(CameraCommand::Shutdown);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn run(commands: Receiver<CameraCommand>, events: Sender<CameraEvent>) {
    let mut session: Option<Camera> = None;

    loop {
        // Idle: wait for a command. Streaming: check for commands without blocking, then fetch a frame.
        let command = if session.is_some() {
            match commands.try_recv() {
                Ok(command) => Some(command),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => break,
            }
        } else {
            match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => break,
            }
        };

        match command {
            Some(CameraCommand::Start { index, name }) => {
                if let Some(mut old) = session.take() {
                    let _ = old.stop_stream();
                }
                match open_camera(index) {
                    Ok(camera) => {
                        let resolution = camera.resolution();
                        session = Some(camera);
                        let _ = events.send(CameraEvent::Started {
                            name,
                            width: resolution.width(),
                            height: resolution.height(),
                        });
                    }
                    Err(message) => {
                        let _ = events.send(CameraEvent::Error(message));
                    }
                }
            }
            Some(CameraCommand::Stop) => {
                if let Some(mut camera) = session.take() {
                    let _ = camera.stop_stream();
                }
                let _ = events.send(CameraEvent::Stopped);
            }
            Some(CameraCommand::Capture) => match session.as_mut() {
                Some(camera) => match grab(camera) {
                    Ok(frame) => {
                        let _ = events.send(CameraEvent::Captured(frame));
                    }
                    Err(message) => {
                        let _ = events.send(CameraEvent::Error(format!("capture failed: {message}")));
                    }
                },
                None => {
                    let _ = events.send(CameraEvent::Error("the camera is not running".into()));
                }
            },
            Some(CameraCommand::Shutdown) => break,
            None => {}
        }

        if session.is_some() {
            let result = session.as_mut().map(grab);
            match result {
                Some(Ok(frame)) => {
                    // A dropped preview frame is harmless, so use try_send and never block here.
                    let _ = events.try_send(CameraEvent::Frame(frame));
                }
                Some(Err(message)) => {
                    // The camera was unplugged or stopped responding. Release it and report the error.
                    session = None;
                    let _ = events.send(CameraEvent::Error(format!(
                        "camera stopped responding ({message}). Check the USB cable and press Start again."
                    )));
                }
                None => {}
            }
        }
    }

    if let Some(mut camera) = session.take() {
        let _ = camera.stop_stream();
    }
}

fn open_camera(index: CameraIndex) -> Result<Camera, String> {
    // Highest frame rate keeps the preview smooth. The resolution is whatever the camera offers at that rate.
    let format = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);
    let mut camera = Camera::new(index, format).map_err(|e| e.to_string())?;
    camera.open_stream().map_err(|e| e.to_string())?;
    Ok(camera)
}

/// Fetches the newest frame from the camera and converts it to RGB.
fn grab(camera: &mut Camera) -> Result<Frame, String> {
    let buffer = camera.frame().map_err(|e| e.to_string())?;
    let image = buffer.decode_image::<RgbFormat>().map_err(|e| e.to_string())?;
    Ok(Frame {
        width: image.width(),
        height: image.height(),
        rgb: image.into_raw(),
    })
}
