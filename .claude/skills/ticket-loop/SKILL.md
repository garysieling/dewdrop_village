---
name: ticket-loop
description: Work one GitHub issue end to end - claim a grilled ticket (or an actionable bug report, which skips grilling), plan how to test it, branch + worktree, implement using the repo's existing verification tools, self-review the diff, merge, then take the next ticket. Use when asked to "take a ticket", "work an issue", "pick a grilled ticket", "do the next ticket", "fix this bug", or run the ticket loop.
allowed-tools:
  - Read
  - Write
  - Edit
  - Glob
  - Grep
  - Bash
context: fork
model: sonnet
---

# Ticket Loop

One ticket at a time, from claim to merged PR. **Never start a second
ticket while one is open.** The loop only moves forward through the stages
below, in order.

Repo: `github.com/garysieling/dewdrop_village`. Pass `-R garysieling/dewdrop_village` to every
`gh` call - you may be standing in a worktree.

## Stage 0 - Find a safe ticket

Only issues labeled **`grilled`** are safe to take - `/grill` already
asked the user the hard questions and recorded the answers on the issue.
(`agent-ready` tickets a human fully specified are also eligible - they
skipped grilling by definition.)

**Actionable bug reports skip grilling.** A crash with a stack trace,
a defect with a clear repro, plainly wrong behavior - there's nothing
to ask when the code just panics, and grilling exists to pin down
feature and design ambiguity, not to gate fixing what's broken. Take
these directly, labeled or not. The bar is "could a reasonable agent
start fixing this without asking anything" - a vague report ("it's
slow sometimes", "feels off") can't, so reproduce it or grill first.

Everything else is not yours: if the user hands you an un-grilled
feature or enhancement ticket, offer to `/grill` it first.

```bash
gh issue list -R garysieling/dewdrop_village --label grilled --state open
gh issue list -R garysieling/dewdrop_village --label agent-ready --state open
gh pr list  -R garysieling/dewdrop_village --state open --search "<N>"   # already claimed?
gh issue view <N> -R garysieling/dewdrop_village --comments             # grilling answers live here
```

- Skip issues with an open PR referencing them, an assignee, or the
  `in-progress` label.
- If no `grilled`/`agent-ready` issues exist, say so and stop. Do not
  promote your own issue to either label.
- Claim it: `gh issue edit <N> -R garysieling/dewdrop_village --add-label in-progress`
  and comment `Taking this - <agent name> (<model>)`.

### Parallel sharding (`queue-N` labels)

Every filed ticket carries one `queue-N` label (N in 1..12). When
you're one of several ticket-loop agents running at once:

1. **Ask the user two things first** (question UI, one call):
   - how many parallel agents are running: 2, 3, 4, or 6 (the divisors
     of 12 — every agent then owns a whole number of queues);
   - which item number this agent is: 1..N.
2. Compute your owned queues: label `queue-q` is yours iff
   `(q - 1) % N == (k - 1) % N`, where N is the agent count and k is
   your item number. E.g. with N=3: agent 1 owns queues 1,4,7,10.
3. Only claim `grilled`/`agent-ready` issues carrying one of your
   `queue-N` labels. Dependency chains share a queue on purpose - a
   chain is all yours or none of it.
4. Issues without any `queue-N` label predate the scheme: they're a
   shared pool any agent may claim; the `in-progress` label still
   arbitrates. (If your shard is empty but the shared pool isn't,
   say so and take from the pool.)
5. Running solo (no parallel agents)? Ignore queue labels entirely.

## Stage 1 - Pull the issue apart

Read the issue and every comment. Then census the code it touches before
planning - the repo's recurring failure is work that lands *unwired*
(see `docs/bug-audit.md` and `docs/unwired-backlog.md` for the autopsy
style):

- Does the capability already exist in `game/`, `sim/`, `session/` but
  never get called, scheduled, or projected? Wiring beats rebuilding.
- Which layer does the change belong to? `docs/architecture.md` is
  law: sim stays deterministic and draws nothing; clients read only
  `UiModel`/`AgentObs`; probe truth stays in tests.
- If it's player-facing, trace the whole path now (Stage 5 checklist) so
  the plan covers every hop, not just the sim.

## Stage 2 - Plan + test plan (fill in the form)

Write the plan into the Ticket Form below. The **test plan must name real
commands from Stage 5** - "it works" is not a test plan. Post the plan +
test plan as a comment on the issue so the user can veto before you
build (the `/grill` comment may already be there - yours comes after it):

```bash
gh issue comment <N> -R garysieling/dewdrop_village --body-file plan.md
```

## Stage 3 - Read the grilling record

The hard questions were already asked by `/grill` - its comment on the
issue holds the answers and judgment calls. Read it along with the issue
body before planning.

Only grill inline (question UI, 1-4 focused questions per call) when
implementation surfaces *genuinely new* ambiguity the grilling didn't
cover - a decision that only became visible once you read the code.
Record any new answers as another issue comment. Don't re-ask what the
grilling comment already settled.

## Stage 4 - Branch + worktree

One worktree per ticket, sibling of the main checkout (the repo already
has ~40 of these). Find the main checkout from wherever you are - never
hardcode a path:

```bash
MAIN=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
WT="$(dirname "$MAIN")/dewdrop-<slug>"
git -C "$MAIN" fetch origin main
git -C "$MAIN" worktree add "$WT" -b <area>/<N>-<slug> origin/main
cd "$WT"
```

- Record `$MAIN` and `$WT` in the Ticket Form - Stage 8 needs them.
- `git -C` does not change your shell's directory; the `cd "$WT"` is
  what puts you in the worktree.

- Branch prefix matches repo convention: `ui/`, `fb/`, `feat/`, `fix/`,
  `art/`, `docs/` - pick the area, keep the issue number: `ui/675-research-meetings`.
- Do ALL work inside the worktree. The main checkout belongs to whoever
  is standing in it.
- Cargo builds per-worktree are slow; reuse a target dir if the machine
  already does (`CARGO_TARGET_DIR=../dewdrop_village/target-<you>` is the game2
  pattern - check what neighboring worktrees do first).

## Stage 5 - Implement + verify with the tools we already have

This is the section that keeps tickets from landing half-wired. Use the
repo's existing verification - do not invent new harnesses.

### Tests (run from the worktree root)

```bash
cargo test -p dewdrop-core --lib <filter>   # iterate: session unit tests
cargo test -p dewdrop-core --lib            # all of them
cargo test -p dewdrop-client --lib          # draw + recorder tests - REQUIRED if anything is drawn
cargo test --workspace                      # full suite, incl. the determinism test
```

- New session tests go in `dewdrop-core/src/session/tests/<subsystem>.rs`
  (see AGENTS.md - never back in `session.rs`).
- Anything the player sees gets a draw test in
  `dewdrop-client/src/tests/<area>.rs`; those tests see only `session`'s
  public API and build games with `Game::new_seeded(MAP_SEED)`.
- If a wire protocol ever lands (`docs/protocol.md` + a `protocol_doc` test),
  protocol changes must update the doc - its JSON examples are tested.
- Windows GNU toolchain: if `getrandom`/`rand` fails needing `dlltool`,
  prepend the self-contained dir to PATH (exact line in AGENTS.md).

### Visual verification (the part agents skip - don't skip it)

```bash
cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame <tick> --zoom 2 --focus <kind> --out evidence/<name>.png
```

- Run from the worktree root (art loads from `assets/`). Then **open the
  BMP and look at it** - the read tool renders images. A dump you didn't
  eyeball verifies nothing.
- Useful flags: `--cam x,y`, `--seed N`, `--weather <name>`,
  `--focus <kind>` (player/house/coop/well), `DEWDROP_DUMP_WALK=dx,dy`
  env to walk the player 8 frames before the shot.
- Perf-sensitive paths: `DEWDROP_BENCH=<tick> cargo run ... --dump-frame <tick>`
  prints update/model/render ms and the slow-section table; new sim work
  gets a `crate::timed!("sim.<name>", ...)` scope.
- Video review: `cargo run -p dewdrop-client --bin record_video --
  --play-time 20 --speedup 4 --out evidence/videos/<name>.gif` - the same
  frames the window shows, watchable.

### The UI-wiring checklist (player-facing tickets)

"Built but unreachable" is this repo's signature bug. For every feature
the player should see or use, verify ALL hops - a miss at any hop is an
unwired feature:

1. **Sim produces it** - the system is actually scheduled (an unscheduled
   `*_tick` is the classic W-0xx bug), the `Game` field exists and updates.
2. **Projected** - `session/view_model.rs` puts it on `UiModel` (or
   `AgentObs` for bots). It respects the public-view rules: no probe truth
   leaks; secrets show as rumour/sign/guess.
3. **Drawn** - `dewdrop-client` renders it (View/hud/panel/inspector) with a
   draw test proving it appears.
4. **Reachable** - the player can trigger it: a `Command`/`CtxAct` variant
   produced by real input, or a clickable/HUD element. A new `CtxAct`
   needs all of: offered in `verbs.rs` (`ctx_actions.push` under the
   right conditions), labelled in `ctx_button` (`session.rs`), an arm in
   the `ctx_act_at` match, and a `ctx_blocked` state. A new `Command`
   needs a producer in `dewdrop_ui.rs` input handling/click handling plus a
   `command_at` arm.
5. **Agent-reachable** - if bots should use it, `AgentCmd`/`AgentObs`
   carry it too (bots can't click).
6. **Docs** - `PLAY.md` controls table if there's a new key/button;
   `docs/protocol.md` if the wire changed.
7. **Census** - grep your new `pub` items for callers; an uncalled `pub fn`
   on a player-facing path is a red flag, not a library seam. If it IS an
   intentional seam, say so in the PR.

## Stage 6 - PR

```bash
git add -A && git commit   # match repo style: short imperative subject
git push -u origin <branch>
gh pr create -R garysieling/dewdrop_village --title "..." --body-file pr.md
```

The PR body carries the completed Ticket Form plus evidence: test
commands run and pass, dump-frame BMP paths, bench numbers if relevant.
End the body with `Closes #<N>`.

### Required: visual evidence embedded in the PR body

Gary reviews PRs on the web - "the code changed" is not evidence. Every
PR body MUST contain at least one inline image; if the change is visible
in motion, a GIF too. The recipe:

```bash
# screenshot (PNG) - pick the tick/flag combo that SHOWS the change
cargo run -p dewdrop-client --bin dewdrop_ui -- --dump-frame <tick> --zoom 2 --focus <kind> --out evidence/pr-<slug>.png
# GIF when it moves - a few seconds of sped-up play through it
cargo run -p dewdrop-client --bin record_video -- --play-time 6 --speedup 2 --out evidence/pr-<slug>.gif
git add evidence/ && git commit -m "PR evidence"   # on the PR branch, before pushing
```

Then embed them in the `--body` so they render inline - blob links with
`?raw=true`, relative paths do NOT render in PR bodies:

```markdown
![frame](https://github.com/garysieling/dewdrop_village/blob/<branch>/evidence/pr-<slug>.png?raw=true)
![walk](https://github.com/garysieling/dewdrop_village/blob/<branch>/evidence/pr-<slug>.gif?raw=true)
```

Exceptions are rare and stated outright in the body (e.g. a pure
refactor where before/after frames are pixel-identical - still dump one
and say that). A PR with no image gets sent back for evidence.

## Stage 7 - Review the diff yourself

There is no automated review bot on this repo, so **the review is
yours - always.** Before merging, re-read the full diff as a reviewer
would, fresh eyes on your own work:

```bash
git diff origin/main...HEAD
```

The checklist:

- **Correctness** - off-by-ones, unwraps that can fire, index-keyed
  data that goes stale when the thing it indexes shifts (the
  `villagers`-parallel-rolls class: check every `usize` field stored
  against the roster, every `foo[i]` read).
- **Determinism** - no std `HashMap`/`HashSet`, no wall clocks, no
  iteration order the seed doesn't decide, in `game/`/`sim/`/
  `session/`/`engine/`.
- **Wire/serde** - `Command`/`UiModel`/protocol changes update
  `docs/protocol.md` and tolerate old clients.
- **Per-frame cost** - nothing O(roster)/O(map) added to every-frame
  paths without a `crate::timed!` scope.
- **Coverage** - a test that fails without the fix. For a bug, the
  test should hit the reported path, not a neighbor.
- **The same bug, elsewhere** - grep for the pattern you just fixed;
  this repo's bugs come in families (unwired features, parallel
  rolls, unscheduled `*_tick`s).

Fix what you find, push, re-read. **Done = a pass with nothing new to
fix** and checks green:

```bash
gh api repos/garysieling/dewdrop_village/pulls/<PR>/reviews    --jq '.[].body[0:200]'
gh api repos/garysieling/dewdrop_village/pulls/<PR>/comments   --jq '.[] | {path, body: .body[0:160]}'
gh pr checks <PR> -R garysieling/dewdrop_village               # if CI exists
```

If a Devin Review round ever does land, treat it as another round of
the same loop: fix each unresolved finding or reply with a
justification if it's wrong, push, and repeat until a round comes
back clean. Merge with a PR comment noting what the self-review
caught (even if the answer is "nothing").

## Stage 8 - Merge, then next ticket

Shell variables don't survive between agent shells - restore both from
the Ticket Form before running this (or re-derive `MAIN` the same way):

```bash
MAIN="<main checkout abs path from the Ticket Form>"
WT="<worktree abs path from the Ticket Form>"
cd "$MAIN"        # the main checkout recorded in Stage 4
gh pr merge <PR> -R garysieling/dewdrop_village --merge        # repo convention: merge commits
git fetch origin --prune
git worktree remove "$WT"
git branch -d <branch>          # -d, only if merged
git push origin --delete <branch>  # if the remote branch remains
gh issue edit <N> -R garysieling/dewdrop_village --remove-label in-progress
```

Merge before cleanup is fully done? The remote branch may already be
deleted by the merge - check `git ls-remote` before pushing a delete.
Only after the issue is closed and the worktree gone do you go back to
Stage 0 for the next `grilled` ticket.

---

## Ticket Form

Fill this in as you go; it becomes the PR body. Keep it honest - an
empty section means the stage didn't happen.

```markdown
## Ticket #___ - <title>
Agent: devin | claude    Started: <date>    PR: #___

### Claim
- Label: grilled/agent-ready -> in-progress at <date>

### Plan
- <what changes, in which layer, which files>

### Test plan (commands actually run)
- cargo test ...: <pass/fail summary>
- dump-frame: evidence/<name>.bmp at tick <N> - <what it shows>

### Questions asked / answers
- From /grill comment: <link or summary>
- New questions this session: Q: ... A: ... (or "none - grilling covered it")

### UI wiring (player-facing only)
- [ ] sim produces it (system scheduled)
- [ ] projected on UiModel/AgentObs
- [ ] drawn + draw test added
- [ ] reachable via Command/CtxAct/input
- [ ] agent-reachable if bots should use it
- [ ] PLAY.md / protocol.md updated if needed

### Branch / worktree
- branch: <area>/<N>-<slug>
- main checkout: <abs path>    worktree: <abs path>

### AI review rounds
- round 1 (<date>): <N> findings - <fixed/replied each>
- final round: clean

### Merge
- merged <sha> <date>; worktree removed; issue closed
```
