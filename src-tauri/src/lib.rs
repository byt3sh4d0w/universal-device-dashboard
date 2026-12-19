pub mod changes;
pub mod collectors;
pub mod core;
mod doctor;
pub mod history;
pub mod icons;
pub mod inventory;
pub mod platforms;
pub mod process_control;
pub mod recorder;
pub mod remote_protocol;
pub mod startup_services;

#[cfg(feature = "remote-pairing")]
pub mod pairing;
#[cfg(feature = "remote-pairing")]
mod remote_battery;

#[cfg(feature = "remote-agent")]
pub mod remote_transport;

#[cfg(feature = "desktop")]
mod desktop;

#[cfg(feature = "desktop")]
pub use desktop::run;
