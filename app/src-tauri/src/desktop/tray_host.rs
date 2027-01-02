/// Whether the desktop shows tray icons now. Linux desktops differ, and on Omarchy and GNOME
/// it depends on what runs in the bar.
#[cfg(target_os = "linux")]
#[must_use]
pub fn is_running() -> bool {
    const WATCHER: &str = "org.kde.StatusNotifierWatcher";

    fn has_watcher() -> zbus::Result<bool> {
        let bus = zbus::blocking::Connection::session()?;
        let names = zbus::blocking::fdo::DBusProxy::new(&bus)?;
        Ok(names.name_has_owner(WATCHER.try_into()?)?)
    }

    // No session bus, no tray.
    has_watcher().unwrap_or(false)
}

/// The taskbar always has one.
#[cfg(not(target_os = "linux"))]
#[must_use]
pub fn is_running() -> bool {
    true
}
