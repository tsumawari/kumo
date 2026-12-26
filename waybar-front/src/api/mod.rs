//! HTTP client layer linking `waybar-front` to the Go REST backend.
//!
//! All methods are blocking (using `ureq`) and should be called via
//! `gio::spawn_blocking` from GTK signal handlers so the UI never stalls.

pub mod client;
pub mod events;
pub mod settings;
pub mod tasks;
pub mod users;
pub mod weights;

#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub use client::{ApiClient, ApiError};
#[allow(unused_imports)]
pub use events::{CreateEventRequest, EventPatch};
#[allow(unused_imports)]
pub use settings::{SettingsPatch, UserSettings};
#[allow(unused_imports)]
pub use tasks::{CreateTaskRequest, TaskPatch};
#[allow(unused_imports)]
pub use users::CreateUserRequest;
#[allow(unused_imports)]
pub use weights::UserWeights;
