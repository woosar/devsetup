mod package_manager;
// The folder is named after the type it is about.
#[allow(clippy::module_inception)]
mod packages;

pub use package_manager::PackageManager;
pub use packages::Packages;
