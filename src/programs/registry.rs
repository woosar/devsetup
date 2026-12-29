use std::process::{Command, Stdio};

use crate::programs::windowless::keep_windowless;

/// Whose variables the registry key holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryScope {
    Machine,
    User,
}

pub fn registry_value(scope: RegistryScope, name: &str) -> Option<String> {
    let key = match scope {
        RegistryScope::Machine => {
            r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment"
        }
        RegistryScope::User => r"HKCU\Environment",
    };
    let mut command = Command::new("reg");
    keep_windowless(&mut command);
    let output = command
        .args(["query", key, "/v", name])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix(name)?.trim_start();
        let (_, value) = rest.split_once("REG_")?;
        let (_, value) = value.split_once(char::is_whitespace)?;
        Some(value.trim().to_string())
    })
}

pub fn registry_env(name: &str) -> Option<String> {
    registry_value(RegistryScope::Machine, name)
        .or_else(|| registry_value(RegistryScope::User, name))
}

/// Sends WM_SETTINGCHANGE("Environment") so Explorer, and the terminals it starts from now
/// on, re-read the registry environment instead of keeping the PATH from their start.
#[cfg(windows)]
pub fn broadcast_environment_change() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: isize,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }
    const HWND_BROADCAST: isize = 0xffff;
    const WM_SETTINGCHANGE: u32 = 0x001a;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    let area: Vec<u16> = "Environment".encode_utf16().chain([0]).collect();
    let mut result = 0usize;
    // SAFETY: `area` is a NUL-terminated UTF-16 string that outlives the call, and `result`
    // is a valid out pointer; the timeout keeps a hung window from blocking the run.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            area.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            5000,
            &mut result,
        );
    }
}

#[cfg(not(windows))]
pub fn broadcast_environment_change() {}
