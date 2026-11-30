# Heckler task runner. Run `just --list` to see all recipes.

[private]
default:
    @just --list

# Install JavaScript dependencies
install:
    pnpm install

# Install JavaScript dependencies with the exact lockfile (as CI does)
install-ci:
    pnpm install --frozen-lockfile

# Run the Tauri app in development mode
dev:
    pnpm tauri dev

# Run the Vite dev server only
dev-web:
    pnpm dev

# Build production installers
build:
    pnpm tauri build

# Build the frontend only
build-web:
    pnpm build

# Preview the frontend build
preview-web:
    pnpm preview

# Type-check Svelte and TypeScript
check:
    pnpm check

# Type-check Svelte and TypeScript in watch mode
check-watch:
    pnpm check:watch

# Lint and format-check frontend and config files
lint:
    pnpm lint

# Format Rust sources
fmt:
    cargo fmt --manifest-path src-tauri/Cargo.toml

# Verify Rust formatting without writing files
fmt-check:
    cargo fmt --manifest-path src-tauri/Cargo.toml -- --check

# Run Clippy with warnings as errors
clippy:
    cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings

# Run Rust unit tests
test:
    cargo test --manifest-path src-tauri/Cargo.toml

# Run every Rust check
rust-check: fmt-check clippy test

# Definition of done from AGENTS.md
all: check lint rust-check

# All checks plus production installers
ci: all build
