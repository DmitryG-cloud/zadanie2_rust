//! CLI front-end for the task manager library.

use std::path::PathBuf;
use std::process;

use clap::{Parser, Subcommand};
use uuid::Uuid;

use task_manager::persistence::JsonPersistence;
use task_manager::{TaskManagerError, TaskStore, UserId};

/// A secure, concurrent task manager.
#[derive(Parser)]
#[command(name = "task_manager", version, about)]
struct Cli {
    /// Path to the data file (default: tasks.json in current directory).
    #[arg(long, default_value = "tasks.json")]
    data: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add a new user.
    AddUser {
        /// The user's name (must be unique).
        name: String,
    },

    /// List all users.
    ListUsers,

    /// Add a new task assigned to a user.
    AddTask {
        /// Title of the task (non-empty).
        title: String,

        /// Optional description.
        #[arg(short, long)]
        description: Option<String>,

        /// ID of the user to assign the task to.
        #[arg(long)]
        assigned_to: u64,
    },

    /// List all tasks.
    ListTasks,

    /// Reassign a task to a different user.
    AssignTask {
        /// UUID of the task.
        task_id: Uuid,

        /// Current assignee (caller) user ID.
        #[arg(long)]
        caller: u64,

        /// New assignee user ID.
        #[arg(long)]
        new_assignee: u64,
    },

    /// Mark a task as completed.
    CompleteTask {
        /// UUID of the task.
        task_id: Uuid,

        /// User ID of the assigned user (caller).
        #[arg(long)]
        caller: u64,
    },

    /// Delete a task.
    DeleteTask {
        /// UUID of the task.
        task_id: Uuid,
    },
}

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("Error: {e}");
        process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), TaskManagerError> {
    let persistence = JsonPersistence::new(&cli.data);
    let store = TaskStore::new(persistence)?;

    match cli.command {
        Command::AddUser { name } => {
            let user = store.add_user(name)?;
            println!("Created user: id={}, name={}", user.id.0, user.name);
        }

        Command::ListUsers => {
            let users = store.list_users()?;
            if users.is_empty() {
                println!("No users.");
            } else {
                for u in &users {
                    println!("  [{}] {}", u.id.0, u.name);
                }
            }
        }

        Command::AddTask {
            title,
            description,
            assigned_to,
        } => {
            let task = store.add_task(title, description, UserId(assigned_to))?;
            println!("Created task: id={}, title={}", task.id, task.title);
        }

        Command::ListTasks => {
            let tasks = store.list_tasks()?;
            if tasks.is_empty() {
                println!("No tasks.");
            } else {
                for t in &tasks {
                    println!(
                        "  [{}] {} (status: {}, assigned to: {})",
                        t.id, t.title, t.status, t.assigned_to.0
                    );
                }
            }
        }

        Command::AssignTask {
            task_id,
            caller,
            new_assignee,
        } => {
            let task = store.assign_task(task_id, UserId(caller), UserId(new_assignee))?;
            println!(
                "Reassigned task {} to user {}",
                task.id, task.assigned_to.0
            );
        }

        Command::CompleteTask { task_id, caller } => {
            let task = store.complete_task(task_id, UserId(caller))?;
            println!("Completed task: {} ({})", task.id, task.title);
        }

        Command::DeleteTask { task_id } => {
            store.delete_task(task_id)?;
            println!("Deleted task: {task_id}");
        }
    }

    Ok(())
}
