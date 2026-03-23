//! Thread-safe task and user store backed by [`RwLock`].
//!
//! The store uses a single [`RwLock`] to allow many concurrent readers
//! while serializing writes. All public methods return [`Result`] and
//! never call `unwrap()`.

use std::collections::HashMap;
use std::sync::RwLock;

use chrono::Utc;
use uuid::Uuid;

use crate::error::TaskManagerError;
use crate::model::{Task, TaskStatus, User, UserId};
use crate::persistence::{JsonPersistence, Snapshot};

/// Inner mutable state protected by the `RwLock`.
struct Inner {
    tasks: HashMap<Uuid, Task>,
    users: HashMap<u64, User>,
    next_user_id: u64,
}

/// A thread-safe store for tasks and users.
///
/// Wrap in `Arc<TaskStore>` to share across threads.
pub struct TaskStore {
    inner: RwLock<Inner>,
    persistence: JsonPersistence,
}

impl TaskStore {
    /// Create a new store, loading existing state from `persistence`.
    pub fn new(persistence: JsonPersistence) -> Result<Self, TaskManagerError> {
        let snapshot = persistence.load()?;
        Ok(Self {
            inner: RwLock::new(Inner {
                tasks: snapshot.tasks,
                users: snapshot.users,
                next_user_id: snapshot.next_user_id,
            }),
            persistence,
        })
    }

    /// Create a store with no persistence (useful for testing).
    pub fn in_memory() -> Self {
        Self {
            inner: RwLock::new(Inner {
                tasks: HashMap::new(),
                users: HashMap::new(),
                next_user_id: 1,
            }),
            persistence: JsonPersistence::new(""),
        }
    }

    // ── Users ───────────────────────────────────────────────────────

    /// Add a new user with the given name. Returns the created user.
    pub fn add_user(&self, name: String) -> Result<User, TaskManagerError> {
        let mut inner = self.write_lock()?;

        // Ensure unique user name.
        if inner.users.values().any(|u| u.name == name) {
            return Err(TaskManagerError::DuplicateUserName(name));
        }

        let id = UserId(inner.next_user_id);
        inner.next_user_id += 1;

        let user = User {
            id,
            name,
        };
        inner.users.insert(id.0, user.clone());

        let snapshot = Self::snapshot(&inner);
        drop(inner);
        self.save(&snapshot)?;

        Ok(user)
    }

    /// List all users.
    pub fn list_users(&self) -> Result<Vec<User>, TaskManagerError> {
        let inner = self.read_lock()?;
        Ok(inner.users.values().cloned().collect())
    }

    // ── Tasks ───────────────────────────────────────────────────────

    /// Create a new task assigned to `assigned_to`.
    pub fn add_task(
        &self,
        title: String,
        description: Option<String>,
        assigned_to: UserId,
    ) -> Result<Task, TaskManagerError> {
        if title.is_empty() {
            return Err(TaskManagerError::EmptyTitle);
        }

        let mut inner = self.write_lock()?;

        if !inner.users.contains_key(&assigned_to.0) {
            return Err(TaskManagerError::UserNotFound(assigned_to));
        }

        let now = Utc::now();
        let task = Task {
            id: Uuid::new_v4(),
            title,
            description,
            assigned_to,
            status: TaskStatus::Pending,
            created_at: now,
            updated_at: now,
        };
        inner.tasks.insert(task.id, task.clone());

        let snapshot = Self::snapshot(&inner);
        drop(inner);
        self.save(&snapshot)?;

        Ok(task)
    }

    /// List all tasks.
    pub fn list_tasks(&self) -> Result<Vec<Task>, TaskManagerError> {
        let inner = self.read_lock()?;
        Ok(inner.tasks.values().cloned().collect())
    }

    /// Update a task's title and/or description.
    ///
    /// Only the assigned user (`caller`) may update the task, and
    /// completed tasks cannot be modified.
    pub fn update_task(
        &self,
        task_id: Uuid,
        caller: UserId,
        new_title: Option<String>,
        new_description: Option<Option<String>>,
    ) -> Result<Task, TaskManagerError> {
        if let Some(ref t) = new_title {
            if t.is_empty() {
                return Err(TaskManagerError::EmptyTitle);
            }
        }

        let mut inner = self.write_lock()?;
        let task = inner
            .tasks
            .get_mut(&task_id)
            .ok_or(TaskManagerError::TaskNotFound(task_id))?;

        if task.status == TaskStatus::Done {
            return Err(TaskManagerError::TaskAlreadyCompleted(task_id));
        }
        if task.assigned_to != caller {
            return Err(TaskManagerError::Unauthorized {
                task_id,
                caller,
            });
        }

        if let Some(title) = new_title {
            task.title = title;
        }
        if let Some(desc) = new_description {
            task.description = desc;
        }
        task.updated_at = Utc::now();

        let task = task.clone();

        let snapshot = Self::snapshot(&inner);
        drop(inner);
        self.save(&snapshot)?;

        Ok(task)
    }

    /// Reassign a task to a different user. Only the current assignee
    /// (`caller`) may do this.
    pub fn assign_task(
        &self,
        task_id: Uuid,
        caller: UserId,
        new_assignee: UserId,
    ) -> Result<Task, TaskManagerError> {
        let mut inner = self.write_lock()?;

        if !inner.users.contains_key(&new_assignee.0) {
            return Err(TaskManagerError::UserNotFound(new_assignee));
        }

        let task = inner
            .tasks
            .get_mut(&task_id)
            .ok_or(TaskManagerError::TaskNotFound(task_id))?;

        if task.status == TaskStatus::Done {
            return Err(TaskManagerError::TaskAlreadyCompleted(task_id));
        }
        if task.assigned_to != caller {
            return Err(TaskManagerError::Unauthorized {
                task_id,
                caller,
            });
        }

        task.assigned_to = new_assignee;
        task.updated_at = Utc::now();

        let task = task.clone();

        let snapshot = Self::snapshot(&inner);
        drop(inner);
        self.save(&snapshot)?;

        Ok(task)
    }

    /// Mark a task as completed. Only the assigned user (`caller`) may
    /// complete the task.
    pub fn complete_task(
        &self,
        task_id: Uuid,
        caller: UserId,
    ) -> Result<Task, TaskManagerError> {
        let mut inner = self.write_lock()?;
        let task = inner
            .tasks
            .get_mut(&task_id)
            .ok_or(TaskManagerError::TaskNotFound(task_id))?;

        if task.status == TaskStatus::Done {
            return Err(TaskManagerError::TaskAlreadyCompleted(task_id));
        }
        if task.assigned_to != caller {
            return Err(TaskManagerError::Unauthorized {
                task_id,
                caller,
            });
        }

        task.status = TaskStatus::Done;
        task.updated_at = Utc::now();

        let task = task.clone();

        let snapshot = Self::snapshot(&inner);
        drop(inner);
        self.save(&snapshot)?;

        Ok(task)
    }

    /// Delete a task by ID.
    pub fn delete_task(&self, task_id: Uuid) -> Result<(), TaskManagerError> {
        let mut inner = self.write_lock()?;
        inner
            .tasks
            .remove(&task_id)
            .ok_or(TaskManagerError::TaskNotFound(task_id))?;

        let snapshot = Self::snapshot(&inner);
        drop(inner);
        self.save(&snapshot)?;

        Ok(())
    }

    // ── Helpers ─────────────────────────────────────────────────────

    fn read_lock(&self) -> Result<std::sync::RwLockReadGuard<'_, Inner>, TaskManagerError> {
        self.inner.read().map_err(|_| TaskManagerError::LockPoisoned)
    }

    fn write_lock(&self) -> Result<std::sync::RwLockWriteGuard<'_, Inner>, TaskManagerError> {
        self.inner.write().map_err(|_| TaskManagerError::LockPoisoned)
    }

    fn snapshot(inner: &Inner) -> Snapshot {
        Snapshot {
            tasks: inner.tasks.clone(),
            users: inner.users.clone(),
            next_user_id: inner.next_user_id,
        }
    }

    fn save(&self, snapshot: &Snapshot) -> Result<(), TaskManagerError> {
        // Skip persistence when path is empty (in-memory mode).
        if self.persistence.path().as_os_str().is_empty() {
            return Ok(());
        }
        self.persistence.save(snapshot)
    }
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn add_and_list_users() {
        let store = TaskStore::in_memory();
        let user = store.add_user("Alice".into()).unwrap();
        assert_eq!(user.name, "Alice");

        let users = store.list_users().unwrap();
        assert_eq!(users.len(), 1);
    }

    #[test]
    fn duplicate_user_name_rejected() {
        let store = TaskStore::in_memory();
        store.add_user("Bob".into()).unwrap();
        let err = store.add_user("Bob".into()).unwrap_err();
        assert!(matches!(err, TaskManagerError::DuplicateUserName(_)));
    }

    #[test]
    fn add_task_with_empty_title_fails() {
        let store = TaskStore::in_memory();
        let user = store.add_user("Alice".into()).unwrap();
        let err = store
            .add_task(String::new(), None, user.id)
            .unwrap_err();
        assert!(matches!(err, TaskManagerError::EmptyTitle));
    }

    #[test]
    fn add_task_unknown_user_fails() {
        let store = TaskStore::in_memory();
        let err = store
            .add_task("Do stuff".into(), None, UserId(999))
            .unwrap_err();
        assert!(matches!(err, TaskManagerError::UserNotFound(_)));
    }

    #[test]
    fn task_lifecycle() {
        let store = TaskStore::in_memory();
        let user = store.add_user("Alice".into()).unwrap();

        let task = store
            .add_task("Write tests".into(), Some("unit tests".into()), user.id)
            .unwrap();
        assert_eq!(task.status, TaskStatus::Pending);

        let updated = store
            .update_task(task.id, user.id, Some("Write all tests".into()), None)
            .unwrap();
        assert_eq!(updated.title, "Write all tests");

        let completed = store.complete_task(task.id, user.id).unwrap();
        assert_eq!(completed.status, TaskStatus::Done);

        // Cannot modify completed task.
        let err = store
            .update_task(task.id, user.id, Some("Nope".into()), None)
            .unwrap_err();
        assert!(matches!(err, TaskManagerError::TaskAlreadyCompleted(_)));
    }

    #[test]
    fn unauthorized_update_rejected() {
        let store = TaskStore::in_memory();
        let alice = store.add_user("Alice".into()).unwrap();
        let bob = store.add_user("Bob".into()).unwrap();

        let task = store
            .add_task("Alice's task".into(), None, alice.id)
            .unwrap();

        let err = store
            .update_task(task.id, bob.id, Some("Hijacked".into()), None)
            .unwrap_err();
        assert!(matches!(err, TaskManagerError::Unauthorized { .. }));
    }

    #[test]
    fn assign_task_to_different_user() {
        let store = TaskStore::in_memory();
        let alice = store.add_user("Alice".into()).unwrap();
        let bob = store.add_user("Bob".into()).unwrap();

        let task = store
            .add_task("Shared work".into(), None, alice.id)
            .unwrap();

        let reassigned = store.assign_task(task.id, alice.id, bob.id).unwrap();
        assert_eq!(reassigned.assigned_to, bob.id);
    }

    #[test]
    fn delete_task_works() {
        let store = TaskStore::in_memory();
        let user = store.add_user("Alice".into()).unwrap();
        let task = store.add_task("Delete me".into(), None, user.id).unwrap();

        store.delete_task(task.id).unwrap();
        assert!(store.list_tasks().unwrap().is_empty());
    }

    #[test]
    fn delete_nonexistent_task_fails() {
        let store = TaskStore::in_memory();
        let err = store.delete_task(Uuid::new_v4()).unwrap_err();
        assert!(matches!(err, TaskManagerError::TaskNotFound(_)));
    }

    #[test]
    fn concurrent_add_tasks() {
        let store = Arc::new(TaskStore::in_memory());

        // Add a user first.
        let user = store.add_user("Worker".into()).unwrap();

        let mut handles = vec![];
        for i in 0..10 {
            let store = Arc::clone(&store);
            let uid = user.id;
            handles.push(thread::spawn(move || {
                store
                    .add_task(format!("Task {i}"), None, uid)
                    .unwrap();
            }));
        }

        for h in handles {
            h.join().expect("thread panicked");
        }

        let tasks = store.list_tasks().unwrap();
        assert_eq!(tasks.len(), 10);
    }

    #[test]
    fn persistence_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");

        // Create store, add data, drop it.
        {
            let p = JsonPersistence::new(path.clone());
            let store = TaskStore::new(p).unwrap();
            let user = store.add_user("Persist".into()).unwrap();
            store
                .add_task("Saved task".into(), None, user.id)
                .unwrap();
        }

        // Reload and verify.
        {
            let p = JsonPersistence::new(path);
            let store = TaskStore::new(p).unwrap();
            let users = store.list_users().unwrap();
            assert_eq!(users.len(), 1);
            assert_eq!(users[0].name, "Persist");

            let tasks = store.list_tasks().unwrap();
            assert_eq!(tasks.len(), 1);
            assert_eq!(tasks[0].title, "Saved task");
        }
    }
}
