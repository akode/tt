# AGENTS.md

## Purpose

This document provides required practices for agentic contributors in this Rust project repository. Agents (including GPT-4, Copilot, Cursor bots, and similar tools) MUST strictly adhere to the following rules and process guidelines to ensure maintainability, style consistency, and reliable automation.

---

## 1. Build, Lint, Test, and Format Commands

### Building the Project
- To build the project, use:
  ```sh
  cargo build
  ```

### Type-checking Only (fast, no binaries built)
- Run:
  ```sh
  cargo check
  ```

### Formatting Code
- Format all code (idempotent, applies `rustfmt` with 2024 edition):
  ```sh
  cargo fmt
  ```
- To check formatting without changing files:
  ```sh
  cargo fmt -- --check
  ```

### Linting with Clippy
- To lint for correctness and idiomatic Rust:
  ```sh
  cargo clippy -- -D warnings
  ```
  - The `-D warnings` flag ensures any linter warning fails the CI.
- To automatically apply eligible lints:
  ```sh
  cargo clippy --fix --allow-dirty --allow-staged
  ```

### Running Tests
- To run all tests:
  ```sh
  cargo test
  ```
- To run a single test (using substring):
  ```sh
  cargo test <substring>
  ```
  - Example:
    ```sh
    cargo test default_config
    ```
- To see all available test names (lists functions):
  ```sh
  cargo test -- --list
  ```

### Installation (for binaries)
- For local dev or release install:
  ```sh
  cargo install --path .
  ```

### Dependency Management
- To update all dependencies to the latest allowed by Cargo.toml:
  ```sh
  cargo update
  ```

---

## 2. Code Style & Best Practices

This project uses pure *idiomatic Rust 2021/2024* enforced by `clippy` and `rustfmt`. All code, including code generated or refactored by agents, MUST adhere to:

### Imports
- Use grouped imports per crate unless there are more than four items; then prefer one per line.
- Group `std`/core imports before third-party, then local (project) modules.
- No unused imports. Clippy will fail unused imports.

### Formatting
- Run `cargo fmt` on every commit; adhere to the automatic style. Agents must not hand-format code.
- Maximum line width: *as set by rustfmt default* (usually 100 chars).
- Indentation is 4 spaces, never tabs.
- All blocks must always use braces `{}`; never rely on single-line implicit scoping.

### Naming Conventions
- Modules, files, and variables: `snake_case`.
- Structs, traits, enums: `CamelCase`.
- Constants and statics: `SCREAMING_SNAKE_CASE`.
- Test functions: descriptive snake_case.
- No non-ASCII names.

### Types and Type-safety
- Prefer explicit types; use `let mut x: T = ...` if the type isn’t obvious.
- Favor returning `Result<T, E>`, never panic or unwrap except in tests or when allowed by project maintainers.
- Use type aliases or newtypes for semantic clarity.
- Do not use `unwrap()` or `expect()` in mainline/production code—handle errors via `?` and propagate up.

### Error Handling
- Error types should implement `std::error::Error` (using crates like `anyhow`, `thiserror`).
- Functions must return `Result<T, E>`, not call `panic!` (except for tests).
- Use descriptive error messages and context for `.context()`.

### Test Practices
- All new logic must be covered by tests.
- Use the form:
  ```rust
  #[test]
  fn meaningful_test_name() { ... }
  ```
- Only use `unwrap` or `expect` in test code.

### Modules and Files
- Each logical component gets its own `mod.rs` or `<name>.rs` file.
- Only expose needed items with `pub`.

### Third-Party Code
- Document new dependencies in PRs.
- No unsafe code unless explicitly reviewed and allowed.

### Comments & Docs
- Use doc comments (`///`) for all public items.
- Use `// explain` for inline descriptions; limit block comments.
- No commented-out code in commits.

### Env, Build, and Dev Requirements
- No `.env` or secrets files checked in.
- All local config should be documented in README.md and AGENTS.md.

### Copilot/Cursor/Agent-specific
- If project adds `.cursorrules`, `.github/copilot-instructions.md`, or `.cursor/rules/` in the future, merge those rules here immediately and prefer them if conflict exists.
- Run build, lint, test, and format before creating or updating PRs.

---

## 3. Miscellaneous Agent Rules
- No emoji in code or commits.
- Always prefer clarity and maintainability over brevity.
- Do not modify LICENSE/README without explicit task.

---
