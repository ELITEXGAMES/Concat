// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Concat contributors

//! Live-mode bridge between the Automation / MCP server thread and the
//! Slint editor window's UI thread (#337).
//!
//! When an AI agent calls `project.open`, `project.get`, `edit.apply`,
//! `edit.undo`, `edit.redo`, or `project.save` on the project currently
//! open in the window, [`WindowLiveBridge`] forwards the call over an
//! `mpsc` channel to the UI thread, wakes the loop, and blocks briefly
//! for the UI thread's reply. Every edit executes on the window's own
//! `Studio` state and republishes the Slint models immediately so the
//! user watches every change live.

use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use concat_api::wire::Command;
use concat_api::{ApiError, EditorView, LiveBridge};

/// How long a server thread waits for the UI thread to run one command.
const LIVE_TIMEOUT: Duration = Duration::from_secs(10);

/// One live-mode request queued for the Slint UI thread.
pub enum LiveCall {
    View {
        path: String,
        reply: mpsc::Sender<Result<EditorView, ApiError>>,
    },
    Apply {
        path: String,
        command: Command,
        reply: mpsc::Sender<Result<EditorView, ApiError>>,
    },
    Undo {
        path: String,
        reply: mpsc::Sender<Result<EditorView, ApiError>>,
    },
    Redo {
        path: String,
        reply: mpsc::Sender<Result<EditorView, ApiError>>,
    },
    Save {
        path: String,
        name: Option<String>,
        reply: mpsc::Sender<Result<(), ApiError>>,
    },
}

/// Shared registry of the window's active project path + command queue.
pub struct Hub {
    active_path: Mutex<Option<String>>,
    tx: mpsc::Sender<LiveCall>,
    rx: Mutex<mpsc::Receiver<LiveCall>>,
}

impl Hub {
    /// Creates a new live-mode hub.
    pub fn new() -> Arc<Self> {
        let (tx, rx) = mpsc::channel();
        Arc::new(Self {
            active_path: Mutex::new(None),
            tx,
            rx: Mutex::new(rx),
        })
    }

    /// Updates which project folder the window currently has open.
    pub fn set_active(&self, path: Option<String>) {
        if let Ok(mut guard) = self.active_path.lock() {
            *guard = path;
        }
    }

    /// Drains all pending calls queued by the server thread.
    /// Call on the Slint UI thread.
    pub fn drain(&self) -> Vec<LiveCall> {
        let mut out = Vec::new();
        if let Ok(rx) = self.rx.lock() {
            while let Ok(call) = rx.try_recv() {
                out.push(call);
            }
        }
        out
    }

    /// Returns a [`LiveBridge`] handle to hand to `concat_api::Api`.
    pub fn bridge(self: &Arc<Self>) -> Arc<dyn LiveBridge> {
        Arc::new(WindowLiveBridge {
            hub: Arc::clone(self),
        })
    }
}

struct WindowLiveBridge {
    hub: Arc<Hub>,
}

impl WindowLiveBridge {
    fn send_and_wait<T>(
        &self,
        make: impl FnOnce(mpsc::Sender<Result<T, ApiError>>) -> LiveCall,
    ) -> Result<T, ApiError> {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.hub
            .tx
            .send(make(reply_tx))
            .map_err(|_| ApiError::failed("the Concat window is no longer running"))?;
        reply_rx
            .recv_timeout(LIVE_TIMEOUT)
            .map_err(|_| ApiError::failed("timed out waiting for the Concat window UI thread"))?
    }
}

impl LiveBridge for WindowLiveBridge {
    fn owns(&self, path: &str) -> bool {
        let norm = |p: &str| p.trim().trim_end_matches(['/', '\\']).to_ascii_lowercase();
        let target = norm(path);
        self.hub
            .active_path
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .is_some_and(|active| norm(&active) == target)
    }

    fn view(&self, path: &str) -> Result<EditorView, ApiError> {
        let path = path.to_owned();
        self.send_and_wait(|reply| LiveCall::View { path, reply })
    }

    fn apply(&self, path: &str, command: Command) -> Result<EditorView, ApiError> {
        let path = path.to_owned();
        self.send_and_wait(|reply| LiveCall::Apply {
            path,
            command,
            reply,
        })
    }

    fn undo(&self, path: &str) -> Result<EditorView, ApiError> {
        let path = path.to_owned();
        self.send_and_wait(|reply| LiveCall::Undo { path, reply })
    }

    fn redo(&self, path: &str) -> Result<EditorView, ApiError> {
        let path = path.to_owned();
        self.send_and_wait(|reply| LiveCall::Redo { path, reply })
    }

    fn save(&self, path: &str, name: Option<String>) -> Result<(), ApiError> {
        let path = path.to_owned();
        self.send_and_wait(|reply| LiveCall::Save { path, name, reply })
    }
}
