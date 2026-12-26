//! Motor de Nexo. La interfaz se compila con la característica desktop.
pub mod agents;
#[cfg(all(windows, feature = "desktop"))]
mod alerts;
pub mod analytics;
#[cfg(all(windows, feature = "desktop"))]
mod bridge;
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(all(windows, feature = "desktop"))]
mod folder_list;
#[cfg(feature = "desktop")]
mod journal;
mod lang;
#[cfg(all(windows, feature = "desktop"))]
mod launch;
#[cfg(feature = "desktop")]
mod library;
#[cfg(all(windows, feature = "desktop"))]
mod live;
#[cfg(all(windows, feature = "desktop"))]
mod new_project;
#[cfg(feature = "desktop")]
mod notify;
#[cfg(feature = "desktop")]
mod orders;
#[cfg(feature = "desktop")]
mod outbox;
pub mod paths;
#[cfg(feature = "desktop")]
mod preview;
pub mod projects;
pub mod providers;
pub mod router;
#[cfg(feature = "desktop")]
mod session;
pub mod terminal;
#[cfg(all(windows, feature = "desktop"))]
mod terminal_links;
#[cfg(all(windows, feature = "desktop"))]
mod update;
#[cfg(windows)]
mod updater;
#[cfg(all(windows, feature = "desktop"))]
mod window_place;
#[cfg(feature = "desktop")]
pub use desktop::run;
