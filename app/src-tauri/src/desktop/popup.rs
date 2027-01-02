use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::ipc::Channel;
use tauri::window::Color;
use tauri::{
    AppHandle, Manager, PhysicalSize, Rect, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::desktop::place::Area;
use crate::dto::OverviewDto;
use crate::tracking::Overview;

/// The page looks at it to know what it shows.
pub const LABEL: &str = "popup";

const WIDTH: f64 = 360.0;
const HEIGHT: f64 = 480.0;
/// As in `tauri.conf.json`.
const BACKGROUND: Color = Color(0x0d, 0x11, 0x17, 0xff);
/// A click on the icon takes the focus from the popup first, which hides it. The same click
/// must not open it again.
const SAME_CLICK: Duration = Duration::from_millis(300);

/// The small window that a click on the tray icon opens, where the system reports the click.
#[derive(Default)]
pub struct Popup {
    shared: Mutex<Shared>,
}

#[derive(Default)]
struct Shared {
    page: Option<Channel<OverviewDto>>,
    /// For a page that connects later.
    latest: Overview,
    hidden_at: Option<Instant>,
}

/// Creates the window hidden. On Windows, a window can't be created while a click is handled.
pub fn set_up(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title("devsetup")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .decorations(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .theme(Some(Theme::Dark))
        .background_color(BACKGROUND)
        .visible(false)
        .build()
        .map(drop)
}

impl Popup {
    pub fn connect(&self, page: Channel<OverviewDto>) {
        let mut shared = self.lock();
        let _ = page.send(OverviewDto::from(&shared.latest));
        shared.page = Some(page);
    }

    pub fn show(&self, overview: &Overview) {
        let mut shared = self.lock();
        if let Some(page) = &shared.page {
            let _ = page.send(OverviewDto::from(overview));
        }
        shared.latest = overview.clone();
    }

    /// Opens the popup beside the tray icon at `icon`, or closes it.
    pub fn toggle(&self, app: &AppHandle, icon: Rect) -> tauri::Result<()> {
        let Some(window) = app.get_webview_window(LABEL) else {
            return Ok(());
        };
        let was_closed_by_this_click = self
            .lock()
            .hidden_at
            .is_some_and(|at| at.elapsed() < SAME_CLICK);
        if was_closed_by_this_click || window.is_visible()? {
            self.hide(app);
            return Ok(());
        }
        move_beside(&window, icon)?;
        window.show()?;
        window.set_focus()
    }

    pub fn hide(&self, app: &AppHandle) {
        let Some(window) = app.get_webview_window(LABEL) else {
            return;
        };
        if window.is_visible().unwrap_or(false) {
            self.lock().hidden_at = Some(Instant::now());
            let _ = window.hide();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

fn move_beside(window: &WebviewWindow, icon: Rect) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let icon = Area::new(
        icon.position.to_physical(scale),
        icon.size.to_physical(scale),
    );
    let center = icon.center();
    let Some(monitor) = window.monitor_from_point(center.x, center.y)? else {
        return Ok(());
    };
    let work_area = monitor.work_area();
    let screen = Area::new(work_area.position.cast(), work_area.size.cast());
    // From the monitor it opens on, since the window may come from one with another scale.
    let size = PhysicalSize::new(
        WIDTH * monitor.scale_factor(),
        HEIGHT * monitor.scale_factor(),
    );
    window.set_position(icon.place_beside(size, &screen))
}
