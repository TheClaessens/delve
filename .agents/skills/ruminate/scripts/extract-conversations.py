#!/usr/bin/env python3
"""Extract user and assistant messages from past Claude Code and Codex sessions.

Usage: extract-conversations.py <output-dir> [options]

Options:
  --project DIR      Project whose sessions to read (default: current directory)
  --source NAME      claude, codex or all (default: all)
  --batches N        Number of batch manifests (default: 1 per 20 sessions, 2 to 10)
  --from YYYY-MM-DD  Include sessions modified on or after this date
  --to YYYY-MM-DD    Include sessions modified on or before this date
  --min-size BYTES   Minimum size in bytes of an uncompressed session (default: 500)

Where sessions come from:
  Claude Code  ${CLAUDE_CONFIG_DIR:-~/.claude}/projects/<encoded cwd>/*.jsonl
  Codex        ${CODEX_HOME:-~/.codex}/{sessions,archived_sessions}/**/rollout-*.jsonl[.zst]

A session belongs to the project when it ran inside the repository or one of its
git worktrees. Codex also records the git remote, so a Codex session from another
clone, or from a worktree that is gone, matches by remote. Claude Code does not,
so a deleted T3 Code worktree matches by the repository name in its path, which
T3 Code lays out as <worktrees>/<repository name>/<branch>. Two repositories with
the same folder name cannot be told apart that way once the worktree is gone.
Subagent sessions are skipped: their prompts come from an agent, not the user.

Answers the user gave to the agent's question cards are included, each with its
question, as [USER ANSWERED] messages.

Output:
  <output-dir>/000_<source>_<id>.txt — extracted messages per session
  <output-dir>/batches/batch_0.txt ... batch_N.txt — file lists for each batch
"""

import argparse
import glob
import io
import json
import os
import re
import shutil
import subprocess
import sys
from datetime import date, datetime

USER_LIMIT = 3000
ASSISTANT_LIMIT = 800

# Context that Codex stores with the user role although the user did not type it.
CODEX_INJECTED = re.compile(r"^(# AGENTS\.md instructions|<([a-z_]+)[ >].*</\2>$)", re.S)


def warn(message):
    print(f"Warning: {message}", file=sys.stderr)


def git(project, *args):
    """Return git output for the project, or "" when git or the repo is missing."""
    try:
        result = subprocess.run(["git", "-C", project, *args], capture_output=True, text=True)
    except OSError:
        return ""
    return result.stdout.strip() if result.returncode == 0 else ""


def normalize_remote(url):
    """Reduce https and ssh forms of a git remote to host/owner/repo."""
    url = re.sub(r"^[a-z+]+://", "", url.strip().lower())
    url = re.sub(r"^[^@/]+@", "", url)
    url = re.sub(r"^([^/:]+):(?:\d+/)?", r"\1/", url)
    return re.sub(r"(\.git)?/*$", "", url)


def t3_worktree_dirs():
    """Return the folders where T3 Code puts worktrees: the default and any custom ones."""
    home = os.environ.get("T3CODE_HOME") or os.path.expanduser("~/.t3")
    dirs = [os.path.join(home, "worktrees")]
    try:
        with open(os.path.join(home, "userdata", "settings.json"), encoding="utf-8") as f:
            settings = json.load(f)
        custom = [settings.get("worktreesDirectory"), *settings.get("previousWorktreesDirectories", [])]
        dirs += [os.path.abspath(os.path.expanduser(d)) for d in custom if d]
    except (OSError, ValueError, AttributeError, TypeError):
        pass
    return {d for path in dirs for d in (path, os.path.realpath(path))}


class Project:
    def __init__(self, path):
        path = os.path.abspath(os.path.expanduser(path))
        root = git(path, "rev-parse", "--show-toplevel") or path
        # The first worktree that git lists is the main checkout.
        worktrees = [line[len("worktree "):]
                     for line in git(path, "worktree", "list", "--porcelain").splitlines()
                     if line.startswith("worktree ")]
        self.roots = sorted({path, root, os.path.realpath(root), *worktrees})
        name = os.path.basename(worktrees[0] if worktrees else root)
        self.t3_dirs = sorted(os.path.join(d, name) for d in t3_worktree_dirs())
        self.remote = normalize_remote(git(path, "remote", "get-url", "origin"))

    def contains(self, cwd):
        if any(cwd == r or cwd.startswith(r.rstrip("/") + "/") for r in self.roots):
            return True
        for folder in self.t3_dirs:
            if cwd.startswith(folder + "/"):
                worktree = cwd[len(folder) + 1:].split("/")[0]
                # One that still exists but is not in roots is another repository's.
                return not os.path.exists(os.path.join(folder, worktree))
        return False


def open_session(path):
    """Open a session file as text, decompressing the .zst form Codex can use."""
    if not path.endswith(".zst"):
        return open(path, encoding="utf-8", errors="replace")
    try:
        from compression import zstd  # Python 3.14+
        return zstd.open(path, "rt", encoding="utf-8", errors="replace")
    except ImportError:
        pass
    if not shutil.which("zstd"):
        raise RuntimeError("compressed session needs the zstd command (brew install zstd)")
    result = subprocess.run(["zstd", "-dcq", path], capture_output=True)
    if result.returncode != 0:
        raise RuntimeError("zstd could not decompress the session")
    return io.StringIO(result.stdout.decode("utf-8", errors="replace"))


def read_records(path):
    with open_session(path) as f:
        for line in f:
            try:
                record = json.loads(line)
            except ValueError:
                continue
            if isinstance(record, dict):
                yield record


def text_parts(content):
    if isinstance(content, str):
        return [content]
    if not isinstance(content, list):
        return []
    return [c["text"] for c in content if isinstance(c, dict) and isinstance(c.get("text"), str)]


def format_message(role, text):
    """Return a labelled, truncated message, or None when it carries no signal."""
    clean = text.strip()
    if len(clean) <= 10:
        return None
    if clean.startswith("<system-reminder>") and clean.endswith("</system-reminder>"):
        return None
    if role == "user":
        return f"[USER]: {text[:USER_LIMIT]}"
    if role == "answers":
        return f"[USER ANSWERED]:\n{text[:USER_LIMIT]}"
    return f"[ASSISTANT]: {text[:ASSISTANT_LIMIT]}"


def format_answers(pairs):
    """Render (question, answer) pairs, leaving out questions without an answer."""
    return "\n".join(f"Q: {q}\nA: {a}" for q, a in pairs if a)


# --- Claude Code ---


def claude_files(project):
    home = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.expanduser("~/.claude")
    found = set()
    for root in project.roots + project.t3_dirs:
        encoded = re.sub(r"[^A-Za-z0-9]", "-", root)
        # The trailing * also finds sessions started in a subdirectory. It finds
        # sibling projects with a longer name too; read_claude drops those by cwd.
        found.update(glob.glob(f"{glob.escape(home)}/projects/{encoded}*/*.jsonl"))
    return sorted(found)


def claude_answers(result):
    """Return the answers in a question card's tool result, or "" for any other result."""
    if not isinstance(result, dict) or "questions" not in result:
        return ""
    answers = result.get("answers")
    if not isinstance(answers, dict):
        return ""
    annotations = result.get("annotations") or {}
    pairs = []
    for question, answer in answers.items():
        notes = (annotations.get(question) or {}).get("notes")
        pairs.append((question, f"{answer} (note: {notes})" if notes else answer))
    return format_answers(pairs)


def read_claude(path, project):
    messages = []
    in_project = False
    for record in read_records(path):
        cwd = record.get("cwd")
        if not in_project and isinstance(cwd, str):
            if not project.contains(cwd):
                return []
            in_project = True
        role = record.get("type")
        message = record.get("message")
        if role not in ("user", "assistant") or not isinstance(message, dict):
            continue
        if record.get("isMeta") or record.get("isSidechain"):
            continue
        messages += [format_message(role, t) for t in text_parts(message.get("content"))]
        messages.append(format_message("answers", claude_answers(record.get("toolUseResult"))))
    return [m for m in messages if m] if in_project else []


# --- Codex ---


def codex_files(project):
    home = os.environ.get("CODEX_HOME") or os.path.expanduser("~/.codex")
    found = []
    for folder in ("sessions", "archived_sessions"):
        for suffix in ("jsonl", "jsonl.zst"):
            found += glob.glob(f"{glob.escape(home)}/{folder}/**/rollout-*.{suffix}", recursive=True)
    # Codex can briefly keep both forms of one session.
    plain = set(found)
    return sorted(f for f in found if not (f.endswith(".zst") and f[:-4] in plain))


def codex_session_matches(meta, project):
    source = meta.get("source")
    if isinstance(source, dict) and ("subagent" in source or "internal" in source):
        return False
    if project.contains(meta.get("cwd") or ""):
        return True
    remote = (meta.get("git") or {}).get("repository_url") or ""
    return bool(project.remote) and normalize_remote(remote) == project.remote


def codex_questions(payload):
    """Return the questions of a request_user_input call by id."""
    try:
        questions = json.loads(payload.get("arguments") or "")["questions"]
        return {q["id"]: q for q in questions}
    except (ValueError, KeyError, TypeError):
        return {}


def codex_answers(questions, output):
    """Return the answers to a request_user_input call, or "" when it was cancelled."""
    try:
        answers = json.loads(output)["answers"]
        pairs = []
        for question_id, answer in answers.items():
            question = questions.get(question_id, {})
            text = "(secret)" if question.get("isSecret") else ", ".join(answer["answers"])
            pairs.append((question.get("question", question_id), text))
        return format_answers(pairs)
    except (ValueError, KeyError, TypeError, AttributeError):
        return ""


def read_codex(path, project):
    # Events are what the user saw and typed. Older sessions store them as
    # user_message and agent_message, newer ones as item_completed. Response items
    # are the model's input, where the same messages repeat next to injected
    # context, so use those only when a session lacks events for either role.
    # Question cards exist only as tool calls, so their answers go in both lists.
    events, items = [], []
    questions = {}
    forked_from = None
    seen_meta = False
    for record in read_records(path):
        payload = record.get("payload")
        if not isinstance(payload, dict):
            continue
        kind = payload.get("type")
        if record.get("type") == "session_meta":
            if seen_meta:
                continue  # a fork carries its parent's metadata as well
            seen_meta = True
            if not codex_session_matches(payload, project):
                return []
            forked_from = payload.get("forked_from_id")
        elif not seen_meta:
            return []
        elif record.get("type") == "event_msg" and kind in ("user_message", "agent_message"):
            role = "user" if kind == "user_message" else "assistant"
            events.append((role, str(payload.get("message") or "")))
        elif record.get("type") == "event_msg" and kind == "item_completed":
            item = payload.get("item") or {}
            role = {"UserMessage": "user", "AgentMessage": "assistant"}.get(item.get("type"))
            if role:
                events += [(role, text) for text in text_parts(item.get("content"))]
        elif record.get("type") == "response_item" and kind == "message":
            role = payload.get("role")
            if role not in ("user", "assistant"):
                continue
            for text in text_parts(payload.get("content")):
                if role == "user" and CODEX_INJECTED.match(text.strip()):
                    continue
                items.append((role, text))
        elif record.get("type") == "response_item" and kind == "function_call":
            if payload.get("name") == "request_user_input":
                questions[payload.get("call_id")] = codex_questions(payload)
        elif record.get("type") == "response_item" and kind == "function_call_output":
            if payload.get("call_id") in questions:
                text = codex_answers(questions[payload["call_id"]], payload.get("output"))
                events.append(("answers", text))
                items.append(("answers", text))
    with_events = {role for role, _ in events}
    if {"user", "assistant"} <= with_events or all(role == "answers" for role, _ in items):
        chosen = events
    else:
        chosen = items
    messages = [m for m in (format_message(r, t) for r, t in chosen) if m]
    if messages and forked_from:
        messages.insert(0, f"[NOTE]: forked from session {forked_from}; may repeat its messages")
    return messages


SOURCES = {"claude": (claude_files, read_claude), "codex": (codex_files, read_codex)}


def main():
    parser = argparse.ArgumentParser(
        description="Extract messages from past Claude Code and Codex sessions of a project."
    )
    parser.add_argument("output_dir", help="Directory to write extracted sessions")
    parser.add_argument("--project", default=".", help="Project directory (default: current)")
    parser.add_argument("--source", choices=["all", *SOURCES], default="all")
    parser.add_argument("--batches", type=int, help="Number of batch manifests (default: by count)")
    parser.add_argument("--from", dest="from_date", type=date.fromisoformat,
                        help="Include sessions modified on or after this date (YYYY-MM-DD)")
    parser.add_argument("--to", dest="to_date", type=date.fromisoformat,
                        help="Include sessions modified on or before this date (YYYY-MM-DD)")
    parser.add_argument("--min-size", type=int, default=500,
                        help="Minimum size in bytes of an uncompressed session (default: 500)")
    args = parser.parse_args()
    if args.batches is not None and args.batches < 1:
        parser.error("--batches must be at least 1")

    project = Project(args.project)
    batch_dir = os.path.join(args.output_dir, "batches")
    os.makedirs(batch_dir, exist_ok=True)

    sessions = []
    for name in SOURCES if args.source == "all" else [args.source]:
        find, read = SOURCES[name]
        count = 0
        for path in find(project):
            modified = os.path.getmtime(path)
            day = datetime.fromtimestamp(modified).date()
            if not path.endswith(".zst") and os.path.getsize(path) < args.min_size:
                continue
            if (args.from_date and day < args.from_date) or (args.to_date and day > args.to_date):
                continue
            try:
                messages = read(path, project)
            except (OSError, RuntimeError) as error:
                warn(f"skipped {path}: {error}")
                continue
            if messages:
                sessions.append((modified, name, path, messages))
                count += 1
        print(f"{name}: {count} sessions", file=sys.stderr)

    sessions.sort(key=lambda s: s[0], reverse=True)
    extracted = []
    for index, (_, name, path, messages) in enumerate(sessions):
        session_id = re.sub(r"\.jsonl(\.zst)?$", "", os.path.basename(path))
        out_path = os.path.join(args.output_dir, f"{index:03d}_{name}_{session_id}.txt")
        with open(out_path, "w", encoding="utf-8") as out:
            out.write("\n\n".join(messages))
        extracted.append(out_path)

    batches = args.batches or min(10, max(2, -(-len(extracted) // 20)))
    for b in range(batches):
        batch_files = extracted[b::batches]
        if not batch_files:
            continue
        with open(os.path.join(batch_dir, f"batch_{b}.txt"), "w", encoding="utf-8") as manifest:
            manifest.write("\n".join(batch_files) + "\n")
        print(f"Batch {b}: {len(batch_files)} sessions", file=sys.stderr)

    # Print output dir for the caller
    print(args.output_dir)


if __name__ == "__main__":
    main()
