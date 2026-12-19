mod cpu_arch;
mod linux_family;
mod os;
mod os_release;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod platform;

pub use linux_family::LinuxFamily;
pub use os::Os;
pub use platform::Platform;
