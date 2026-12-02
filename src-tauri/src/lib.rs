pub mod collectors;
pub mod core;
pub mod platforms;

#[cfg(feature = "desktop")]
mod desktop;

#[cfg(feature = "desktop")]
pub use desktop::run;
