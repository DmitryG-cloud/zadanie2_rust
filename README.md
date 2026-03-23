# Task Manager

A secure, concurrent task manager implemented in Rust as both a **library crate** and a **CLI application**.

## Project Architecture

```
task_manager/
  Cargo.toml
  src/
    lib.rs          # Library root, re-exports public API
    model.rs        # Domain types: Task, User, TaskStatus, UserId
    error.rs        # Custom TaskManagerError enum
    store.rs        # Thread-safe TaskStore (RwLock-based) + tests
    persistence.rs  # Crash-safe JSON persistence layer
    bin/
      main.rs       # CLI application using clap
```

### Module Responsibilities

| Module | Purpose |
|--------|---------|
| `model` | Defines `Task`, `User`, `UserId` (newtype), and `TaskStatus` enum |
| `error` | Custom `TaskManagerError` with `Display`, `Error`, and `From` impls |
| `store` | `TaskStore` — the core API. All operations are thread-safe via `RwLock` |
| `persistence` | `JsonPersistence` — atomic writes to JSON files on disk |
| `bin/main` | CLI front-end with clap subcommands |

## Concurrency Model

- `TaskStore` wraps its mutable state in a `std::sync::RwLock`, allowing **multiple concurrent readers** or **one exclusive writer** at a time.
- Share the store across threads by wrapping it in `Arc<TaskStore>`.
- Lock poisoning is handled gracefully — all lock acquisitions return `Result` and propagate a `LockPoisoned` error rather than panicking.

## Persistence Approach

- State is serialized to JSON using `serde` / `serde_json`.
- **Crash safety**: writes go to a `.tmp` file first, then `fs::rename` atomically replaces the target file. This ensures no partial writes on crash.
- On startup, the store loads from the JSON file (or starts fresh if none exists).

## Build and Run

```bash
# Build
cargo build

# Run the CLI
cargo run -- --help

# Examples
cargo run -- add-user "Alice"
cargo run -- add-task "Write docs" --assigned-to 1
cargo run -- list-tasks
cargo run -- complete-task <TASK_UUID> --caller 1
cargo run -- delete-task <TASK_UUID>

# Custom data file location
cargo run -- --data my_state.json list-tasks
```

## Run Tests

```bash
cargo test
```

All tests are deterministic and do not rely on external state. The test suite includes:

- **Unit tests** for every core operation (add, update, complete, delete, assign)
- **Error-case tests** (empty title, unknown user, unauthorized, duplicate name, completed task modification)
- **Concurrency test** spawning 10 threads adding tasks simultaneously
- **Persistence round-trip test** using `tempfile` for isolation

## Dependencies

| Crate | Purpose |
|-------|---------|
| `uuid` | Globally unique task IDs (v4) |
| `serde` + `serde_json` | Serialization and JSON persistence |
| `clap` | CLI argument parsing with derive macros |
| `chrono` | Timestamps with serde support |
| `tempfile` (dev) | Temporary directories for persistence tests |

## Design Decisions

- **No `unwrap()` in production code** — all fallible operations return `Result<T, TaskManagerError>`.
- **No `unsafe` code**.
- **Newtype `UserId`** prevents mixing raw integers with user IDs.
- **Minimal cloning** — data is cloned only when returning owned values across the lock boundary.
- Tasks can only be modified by the assigned user; completed tasks are immutable.
