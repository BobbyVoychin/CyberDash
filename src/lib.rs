//! CyberDash: a small, very light system dashboard for the desktop.

pub mod heat;
#[cfg(test)]
mod hostile;
pub mod json;
pub mod model;
pub mod readings;
pub mod settings;
pub mod speedtest;
pub mod ui;
pub mod update;
pub mod weather;

#[cfg(windows)]
pub mod win;
