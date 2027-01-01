# Brain

The `brain/` directory is an Obsidian vault — persistent memory across sessions, shared by Claude Code and Codex.

- **Read first.** Read brain files relevant to your task before acting.
- **Write** after mistakes, corrections, or notable codebase learnings.
- **Structure:** One topic per file. Directories with `[[wikilink]]` indexes — no inlined content.
- **Maintain:** Delete outdated notes and stale artifacts.
- **Public repository.** Never write secrets, personal details, or private client information to `brain/`, and do not quote past conversations in it. Paraphrase the lesson.

# Bevy first

Before you plan or build a feature, check what Bevy already offers for it, and use that whenever it fits.

- Start with `brain/codebase/bevy-features.md`. It lists what the game uses, what was rejected and why, and what waits for a design decision.
- Then look in the source and examples of the Bevy version in `Cargo.toml`, in `~/.cargo/registry/src/*/`. Do not rely on memory, because Bevy changes a lot between versions.
- Write your own version, or add another crate, only when Bevy has nothing that fits or its feature makes the game worse. Say which feature you considered and why you did not use it.
- The rules of the game in `src/catalog.rs`, `src/factory.rs`, `src/simulation.rs` and `src/hotbar.rs` still run without Bevy's systems. Use Bevy for everything around them.
- Update `bevy-features.md` when you start using a feature or reject one. Review the whole list again when Bevy is upgraded.

# Agent setup

- Skills live in `.agents/skills/`, where Codex finds them. `.claude/skills/` holds one symlink per skill for Claude Code. Edit the real file, and add a symlink when you add a skill.
- Both platforms run the same scripts in `.claude/hooks/`, registered in `.claude/settings.json` and `.codex/hooks.json`. Change both registrations together.
