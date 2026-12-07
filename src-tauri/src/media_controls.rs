use std::sync::Mutex;
use std::time::Duration;

use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};
use tauri::{AppHandle, Emitter, Manager};

use crate::models::TrackInfo;

pub struct SystemMediaManager {
    controls: Mutex<Option<MediaControls>>,
}

impl SystemMediaManager {
    pub fn new() -> Self {
        Self {
            controls: Mutex::new(None),
        }
    }

    pub fn init(&self, app_handle: &AppHandle) {
        #[cfg(target_os = "windows")]
        let hwnd = app_handle
            .get_webview_window("main")
            .and_then(|w| w.hwnd().ok())
            .map(|h| h.0 as *mut std::ffi::c_void);

        #[cfg(not(target_os = "windows"))]
        let hwnd: Option<*mut std::ffi::c_void> = None;

        let config = PlatformConfig {
            dbus_name: "sonido",
            display_name: "Sonido",
            hwnd,
        };

        let Ok(mut controls) = MediaControls::new(config) else {
            return;
        };

        let handle = app_handle.clone();
        if controls
            .attach(move |event: MediaControlEvent| {
                let action = match event {
                    MediaControlEvent::Play => "play",
                    MediaControlEvent::Pause => "pause",
                    MediaControlEvent::Toggle => "toggle",
                    MediaControlEvent::Next => "next",
                    MediaControlEvent::Previous => "previous",
                    MediaControlEvent::Stop => "stop",
                    _ => return,
                };
                let _ = handle.emit("sonido://media-key", action);
            })
            .is_ok()
        {
            if let Ok(mut guard) = self.controls.lock() {
                *guard = Some(controls);
            }
        }
    }

    pub fn update_metadata(&self, track: &TrackInfo) {
        if let Ok(mut guard) = self.controls.lock() {
            if let Some(controls) = guard.as_mut() {
                let _ = controls.set_metadata(MediaMetadata {
                    title: Some(&track.title),
                    artist: Some(&track.artist),
                    album: Some(&track.album),
                    duration: if track.duration_ms > 0 {
                        Some(Duration::from_millis(track.duration_ms))
                    } else {
                        None
                    },
                    ..Default::default()
                });
            }
        }
    }

    pub fn update_playback(&self, is_playing: bool, position_ms: u64) {
        if let Ok(mut guard) = self.controls.lock() {
            if let Some(controls) = guard.as_mut() {
                let pos = Some(MediaPosition(Duration::from_millis(position_ms)));
                let state = if is_playing {
                    MediaPlayback::Playing { progress: pos }
                } else {
                    MediaPlayback::Paused { progress: pos }
                };
                let _ = controls.set_playback(state);
            }
        }
    }
}
