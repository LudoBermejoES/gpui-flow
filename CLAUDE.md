# Project Instructions for AI Agents

This file provides instructions and context for AI coding agents working on this project.

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:1105d646 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->


## This project

gpui-flow, the port of xyflow (React Flow 13.1.0) to gpui, taken to every feature of xyflow. It is a
fork of `alexnguyen03/gpui-flow` (remote `upstream`). `README.md` describes the crates.

| Path | What it is |
|---|---|
| `crates/gpui-flow-core` | types, changes, graph helpers, edge paths; no UI |
| `crates/gpui-flow` | the `Flow` entity; `cargo run -p gpui-flow --example basic` |
| `docs/guide` | the guide for users; `cargo test` compiles its Rust examples. A new option goes into it |
| `docs/api-ledger.tsv` | every prop, field, method, hook and export of xyflow, with its proof or the reason why it does not apply |
| `docs/test-ledger.tsv` | every test of xyflow, with what the port did with it |
| `tools/*.mjs` | build the ledgers and record what xyflow does, for the Rust tests to replay |
| `.ref/xyflow` | git-ignored xyflow, built. Setup: `git clone --depth 1 --branch '@xyflow/react@13.1.0' https://github.com/xyflow/xyflow .ref/xyflow && cd .ref/xyflow && pnpm install --frozen-lockfile --ignore-scripts && pnpm --filter @xyflow/system --filter @xyflow/react build` |

`scripts/check.sh` is the gate (fmt, clippy, tests, `openspec validate`). Work test-first; expected
values come from xyflow, not from the port's own output (`port-xyflow` skill).

**This repository is public**, beads and OpenSpec included. Nothing about the owner's other projects,
employer or machine goes into code, commits, beads or specs.

Changes from `upstream` are merged by the orchestrator. Pull requests to it are the owner's decision.

## Git (team-maintainer profile)

This repository opts in: the orchestrator commits and pushes per closed bead and syncs beads
without asking. Run `timeout 120 bd dolt push` (a sync without network can hang and hold the lock).
Implementers commit on their branch and never push.

## How we work with agents

**Principles.** Give agents the goal, the reason and the completion criteria (a bead's acceptance),
not the steps; prescribe steps only where order matters. Check finished work once against those
criteria, send back specific failures, cap retries. Delegation is a judgement call. Boundaries stay
hard: who merges, who closes beads, owner approvals. Agents report a broken harness instead of
working around it.

**Roles.** The main session is the **orchestrator**. It delegates when that pays: parallel work,
work that needs a lot of context it does not need to keep, or a review not anchored on its own
reasoning. Small changes it makes itself. It owns merges (via the integrator), window
checks and closing beads. **Implementers** work in `.claude/worktrees/<name>` on branch
`worktree-<name>`. The **integrator** merges them one by one and runs `scripts/check.sh` after each.
**Reviewers** are read-only: one review per finished branch, at most 2 fix rounds. Outside an epic,
ask for one when a mistake would be hard to see (gestures, coordinate changes, focus).

**Flow.** owner asks -> `/openspec-propose` (spec, design, epic, beads incl. `owner-check`) ->
`/implement-epic` -> orchestrator closes beads -> owner-check -> `/openspec-archive-change`.
A fix that changes no specified behaviour is one bead with an acceptance, without OpenSpec.

**Running an epic.** `/implement-epic`, or the Workflow tool with
`{name: "implement-epic", args: {epic: "<id>"}}` (`maxGroups`, default 2; `dryRun`). Start with
`dryRun: true`; the first real run is an epic of at most three beads. It never closes beads and
skips `owner-check` beads. A workflow created after the session started is not found by
name: use `scriptPath` or restart.

**Quality gate.** The `SubagentStop` hook `scripts/dev/agent-gate.sh` checks a worktree agent's
changes and blocks it (max 3 times) until they pass.

**Worktrees.** One `target/` per worktree. After every run:
`scripts/dev/clean-worktrees.sh --dry-run`, then without it. Keep at most 2 or 3 Rust builds at once.

**Windows on screen.** Agents never open them; the orchestrator does, once per merge (`verify-ui`).

**CodeGraph.** Only if `.codegraph/` exists; indexing is the owner's decision.

### Skills and agents

| Task | Use |
|---|---|
| Porting a function, prop, hook or component | `port-xyflow` skill; `rust-engineer` agent |
| The gpui view | `gpui` skill; `verify-ui` to check it on screen |
| A new feature or a change to one | `openspec-*` skills with beads |
| Bugs, differences from xyflow | `debugger` |
| Restructuring, performance, dependencies, docs | `refactoring-specialist`, `performance-engineer`, `dependency-manager`, `documentation-engineer` |
| Review, coverage, untrusted input | `code-reviewer`, `qa-expert`, `security-auditor` (read-only) |
| Merging worktree branches | `integrator` |

## OpenSpec + beads

OpenSpec is the contract (proposal, specs, design); beads is the task list. Schema `spec-beads`:
there is no `tasks.md`. Each change has one epic and task issues labelled `openspec:<change>`,
indexed in `beads.md` (never ticked). The apply skill's checkbox steps do not apply. The archive
skill cannot see beads: run `bd show <epic>` and stop if anything is open.

`/openspec-apply-change` or "work on X": `bd ready`, `bd update <id> --claim`, implement, run the
acceptance, `bd close <id> --reason "<what was verified>"`.
