# Librarian

A small CLI for managing per-project symlinks from a shared knowledge library into Claude Code's `.claude/rules/` directory.

Claude Code automatically loads every `.md` file under `.claude/rules/` into its context at session start. If you keep reusable instructions or conventions in one central place, Librarian lets you pick which of those topics apply to a given project and wires them up with symlinks.

## How it works

You maintain a directory of shared knowledge somewhere on your machine - by default `~/.dotfiles/claude/shared-knowledge/`, but this is configurable. Each topic is a single `.md` file at the root of that directory. For example:

```
shared-knowledge/
├── rspec.md
├── rspec/
│   ├── cli.md
│   ├── matchers.md
│   └── rails.md
├── jj.md
└── jj/
    ├── conflicts.md
    └── workspaces.md
```

A "topic" is identified by a root-level `.md` file. Topics may have an optional sibling directory (e.g. `rspec/`) containing supplemental reference material that the main file points to by absolute path. Claude reads supplemental files on demand; only the main file is auto-loaded into context.

When you run `librarian` inside a project, it:

1. Scans the shared knowledge directory for available topics.
2. Detects which topics are already symlinked into the project's `.claude/rules/`.
3. Shows an interactive checklist (pre-checked for currently-linked topics).
4. On confirmation, creates or removes symlinks to match your selections.

Only the main topic file is symlinked. Supplemental directories are never touched.

## Install

From a clone of this repository:

```sh
cargo install --path .
```

Or build a release binary and put it on your `PATH` yourself:

```sh
cargo build --release
# binary at ./target/release/librarian
```

Requires a Rust toolchain (edition 2024).

## Usage

Run it from the root of any project:

```sh
librarian
```

You'll get an interactive checklist of available topics. Toggle selections with space, confirm with enter, cancel with escape or ctrl-c. Librarian will create `.claude/rules/` if it doesn't yet exist.

```
librarian --help
```

shows usage and the path to your config file.

## Configuration

On first run, Librarian creates a config file at `$XDG_CONFIG_HOME/librarian/config.toml` (falling back to `~/.config/librarian/config.toml`):

```toml
shared_knowledge_dir = "~/.dotfiles/claude/shared-knowledge"
rules_dir = ".claude/rules"
```

- `shared_knowledge_dir` - absolute path (with `~` expansion) to your shared knowledge directory.
- `rules_dir` - path relative to the project root where symlinks are created.

Both keys are optional; omitted keys fall back to the defaults above.

## Behavior worth knowing

- **Non-managed files are left alone.** If `.claude/rules/<topic>.md` already exists as a regular file or as a symlink pointing somewhere outside your shared knowledge directory, Librarian flags it as a conflict and excludes it from the checklist. It will not overwrite anything it didn't create.
- **Broken symlinks are flagged, not silently removed.** A symlink whose target has been deleted is shown in the checklist as `[broken symlink]` and treated as selected, so you can uncheck it to clean up.
- **Removing a topic only removes the symlink.** The source file and any supplemental directory are never modified.
