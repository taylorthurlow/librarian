# Librarian — background

## What this tool does

Librarian is a CLI that manages symlinks from a shared knowledge library into a project's `.claude/rules/` directory. Claude Code (an AI coding assistant) automatically loads all `.md` files in `.claude/rules/` into its context at session start. This tool lets the user choose which shared knowledge topics to include for a given project.

## Shared knowledge structure

The shared knowledge library lives at `~/.dotfiles/claude/shared-knowledge/`. This directory is also symlinked to `~/.claude/shared-knowledge/`.

Each topic consists of:

- A **main file** (e.g. `rspec.md`) — loaded into Claude Code's context automatically when symlinked into `.claude/rules/`.
- An optional **supplemental directory** (e.g. `rspec/`) — contains reference files that are NOT auto-loaded. The main file references these by absolute path so Claude can read them on demand.

Current contents:

```
~/.dotfiles/claude/shared-knowledge/
├── interaktor.md
├── interaktor/
│   └── organizers.md
├── jj_jujutsu_vcs.md
├── jj/
│   ├── conflicts.md
│   ├── remotes.md
│   └── workspaces.md
├── labworks.md
├── rspec.md
└── rspec/
    ├── cli.md
    ├── matchers.md
    └── rails.md
```

A "topic" is identified by a main `.md` file at the root of the shared-knowledge directory. The supplemental directory (if it exists) is not relevant to symlink management — only the main file is symlinked.

## How symlinking works

When the user selects a topic for a project:

1. The tool creates `.claude/rules/` in the current working directory if it doesn't exist.
2. It creates a symlink: `.claude/rules/<topic>.md` → `~/.dotfiles/claude/shared-knowledge/<topic>.md`

When the user deselects a topic:

1. The tool removes the symlink at `.claude/rules/<topic>.md`.
2. It does NOT touch the source file or supplemental directory.

The supplemental directory is never symlinked. Only the main `.md` file is.

## Expected behavior

When run, the tool should:

1. Discover all available topics by scanning `~/.dotfiles/claude/shared-knowledge/` for root-level `.md` files.
2. Detect which topics are already symlinked into the current project's `.claude/rules/` directory (by checking for symlinks whose targets point into the shared-knowledge directory).
3. Present an interactive checklist where the user can toggle topics on/off (pre-checked if already symlinked).
4. On confirmation, create or remove symlinks to match the user's selections.

## Edge cases to handle

- The current directory might not have a `.claude/` or `.claude/rules/` directory yet.
- `.claude/rules/` might contain other non-symlink `.md` files or symlinks to other locations — the tool should not touch those.
- A symlink in `.claude/rules/` might be broken (target deleted) — treat it as selected but flag it.
- The shared-knowledge directory path should be configurable or at least defined as a constant, not hardcoded in multiple places.
