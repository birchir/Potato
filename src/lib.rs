pub mod config;
pub mod files;
pub mod tweaks;
pub mod version;
pub mod app;
pub mod widgets;
pub mod engine;
#[cfg(windows)]
pub mod tray;
#[cfg(windows)]
pub mod helper;
#[cfg(not(windows))]
#[path = "helper_demo.rs"]
pub mod helper;
#[cfg(windows)]
pub mod system;
// fake accounts and clients, so the window can be drawn and checked on any OS (tests/window.rs)
#[cfg(not(windows))]
#[path = "system_demo.rs"]
pub mod system;
pub mod rejoin;
pub mod report;
pub mod card;
pub mod rdp;
pub mod light;
pub mod live;
pub mod balance;
#[cfg(windows)]
pub mod fps;
#[cfg(not(windows))]
#[path = "fps_demo.rs"]
pub mod fps;
pub mod power;
pub mod avatars;
pub mod preview_shared;
#[cfg(windows)]
pub mod preview;
#[cfg(not(windows))]
#[path = "preview_demo.rs"]
pub mod preview;
pub mod relay;
pub mod stage;
pub mod setup;
pub mod watch;
#[cfg(windows)]
pub mod viewer;
