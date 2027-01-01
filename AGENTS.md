# Brain

The `brain/` directory is an Obsidian vault — persistent memory across sessions, shared by Claude Code and Codex.

- **Read first.** Read brain files relevant to your task before acting.
- **Write** after mistakes, corrections, or notable codebase learnings.
- **Structure:** One topic per file. Directories with `[[wikilink]]` indexes — no inlined content.
- **Maintain:** Delete outdated notes and stale artifacts.
- **Public repository.** Never write secrets, personal details, or private client information to `brain/`, and do not quote past conversations in it. Paraphrase the lesson.

# Agent setup

- Skills live in `.agents/skills/`, where Codex finds them. `.claude/skills/` holds one symlink per skill for Claude Code. Edit the real file, and add a symlink when you add a skill.
- Both platforms run the same scripts in `.claude/hooks/`, registered in `.claude/settings.json` and `.codex/hooks.json`. Change both registrations together.
