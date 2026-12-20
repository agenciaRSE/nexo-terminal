//! Motor de Nexo. La interfaz se compila con la característica desktop.
pub mod agents;
pub mod analytics;
#[cfg(feature = "desktop")]
mod desktop;
pub mod paths;
pub mod projects;
pub mod providers;
pub mod router;
pub mod terminal;
#[cfg(feature = "desktop")]
pub use desktop::run;
