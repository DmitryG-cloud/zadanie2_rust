//! Custom error types for the task manager.

use std::fmt;

/// All possible errors that can occur in the task manager.
#[derive(Debug)]
pub enum TaskManagerError {
    /// Task with the given ID was not found.
    TaskNotFound(uuid::Uuid),
    /// User with the given ID was not found.
    UserNotFound(crate::model::UserId),
    /// Task title must not be empty.
    EmptyTitle,
    /// Only the assigned user may modify this task.
    Unauthorized {
        task_id: uuid::Uuid,
        caller: crate::model::UserId,
    },
    /// Completed tasks cannot be modified.
    TaskAlreadyCompleted(uuid::Uuid),
    /// A user with this name already exists.
    DuplicateUserName(String),
    /// IO error during persistence.
    Io(std::io::Error),
    /// Serialization / deserialization error.
    Serde(serde_json::Error),
    /// The internal lock was poisoned.
    LockPoisoned,
}

impl fmt::Display for TaskManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TaskNotFound(id) => write!(f, "task not found: {id}"),
            Self::UserNotFound(id) => write!(f, "user not found: {}", id.0),
            Self::EmptyTitle => write!(f, "task title must not be empty"),
            Self::Unauthorized { task_id, caller } => {
                write!(f, "user {} is not assigned to task {task_id}", caller.0)
            }
            Self::TaskAlreadyCompleted(id) => write!(f, "task {id} is already completed"),
            Self::DuplicateUserName(name) => write!(f, "user name already exists: {name}"),
            Self::Io(e) => write!(f, "io error: {e}"),
            Self::Serde(e) => write!(f, "serialization error: {e}"),
            Self::LockPoisoned => write!(f, "internal lock poisoned"),
        }
    }
}

impl std::error::Error for TaskManagerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Serde(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for TaskManagerError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for TaskManagerError {
    fn from(e: serde_json::Error) -> Self {
        Self::Serde(e)
    }
}
