use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsConfig {
    pub enabled: bool,
    pub font_scale: f32,
    pub opacity: f32,
    pub click_through: bool,
    pub offset_ms: i64,
    #[serde(default = "default_lyrics_provider")]
    pub provider: String,
}

fn default_lyrics_provider() -> String {
    String::from("auto")
}

impl Default for LyricsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            font_scale: 1.0,
            opacity: 0.86,
            click_through: false,
            offset_ms: 0,
            provider: default_lyrics_provider(),
        }
    }
}

pub const LYRICS_WINDOW_LABEL: &str = "lyrics-overlay";

pub fn apply_lyrics_window(app: &AppHandle, config: &LyricsConfig) -> Result<(), String> {
    if !config.enabled {
        if let Some(existing) = app.get_webview_window(LYRICS_WINDOW_LABEL) {
            let _ = existing.close();
        }
        return Ok(());
    }

    if let Some(existing) = app.get_webview_window(LYRICS_WINDOW_LABEL) {
        let _ = existing.set_always_on_top(true);
        let _ = existing.set_ignore_cursor_events(config.click_through);
        let _ = app.emit_to(LYRICS_WINDOW_LABEL, "sonido://lyrics-config", config);
        return Ok(());
    }

    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| app.available_monitors().ok().and_then(|m| m.into_iter().next()));

    let win_w = 720.0_f64;
    let win_h = 168.0_f64;
    let (pos_x, pos_y) = if let Some(m) = monitor {
        let scale = m.scale_factor();
        let lw = m.size().width as f64 / scale;
        let lh = m.size().height as f64 / scale;
        let mx = m.position().x as f64 / scale;
        let my = m.position().y as f64 / scale;
        (mx + (lw - win_w) * 0.5, my + lh - win_h - 68.0)
    } else {
        (260.0, 560.0)
    };

    let win = WebviewWindowBuilder::new(
        app,
        LYRICS_WINDOW_LABEL,
        WebviewUrl::App("lyrics.html".into()),
    )
    .title("Sonido Lyrics Overlay")
    .transparent(true)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .shadow(false)
    .resizable(true)
    .focused(false)
    .position(pos_x, pos_y)
    .inner_size(win_w, win_h)
    .min_inner_size(420.0, 110.0)
    .build()
    .map_err(|e| format!("Failed creating lyrics overlay window: {e}"))?;

    let _ = win.set_always_on_top(true);
    let _ = win.set_ignore_cursor_events(config.click_through);
    let _ = win.show();

    Ok(())
}
