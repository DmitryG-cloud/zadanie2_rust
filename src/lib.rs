//! # Task Manager
//!
//! A secure, concurrent task manager library that provides thread-safe
//! task and user management with JSON persistence.

pub mod error;
pub mod model;
pub mod persistence;
pub mod store;

pub use error::TaskManagerError;
pub use model::{Task, TaskStatus, User, UserId};
pub use store::TaskStore;
