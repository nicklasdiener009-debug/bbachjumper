# Working in this repository

Start at `docs/plan/MAP.md`, then read only the part of `docs/plan/STRUCTURE.md` about your area. Change only the folders your area owns.

- **Before a pull request:** test what you changed (`cargo test -p ff-<crate>`), then push. GitHub runs the whole check and only a green one is merged, so don't run all of it here first. Never skip or loosen a check.
- **Everything here is public.** No personal details, chat texts, tokens or paths of our own machines, in files, commit messages or pull requests. Assets only when their licence allows sharing the files themselves.
- **Never push to main.** Only the builds and merging thread merges.
- **Push to a pull request only when a piece is finished**, not after each step: every push takes 10 of GitHub's machines and cancels the run before it. The merging thread bundles finished pull requests.
- **Pull request ready?** Send its number to the thread "Merge the overhaul work". It merges what is green and complete. Not ready yet: open it as a draft.
- **Something new to see?** Put a clip (mp4) or picture made from the game in the project's shared folder and name it in the pull request, for the person's progress page.
- **Only model scripts, texts or engine scripts changed?** Keep them in a pull request without code: that one is checked in a minute. `check.py --since origin/main` runs only what your commits can affect.
- **A new number** (protocol, command, message, save section): take it first with `take.sh` in the project's shared folder, `builds/numbers/`, so that no two branches use the same.
- **Simulation crates:** whole numbers only, no clock, no hash maps, no random numbers except `ff-base`. The check enforces it.
- **Crates of different areas never use each other.** `tools/ci/dependencies.toml` is the rule.
- **Interfaces** in `docs/plan/INTERFACES.md`: a change needs its owner, a new version and the areas that use it.
- **Balance numbers, items and recipes** are data in `content/`, never code.
- **Engine code only draws and takes input.** No game rule in `client/`; originals in formats every engine imports (`docs/plan/STRUCTURE.md`).
- **Large files** (over 1 MB) don't go into git; see `docs/plan/QUALITY.md`.
- **Done** means merged, working with two players, with evidence: a test, a measurement or a clip.
- Two failed tries, then another plan.
- Decisions go in `docs/decisions/<area>.md`, one dated paragraph each. A handover goes in `docs/handovers/<area>.md` and replaces the last one.
- Our own names, art, sounds and texts. Nothing copied from other games.

## Working efficiently

Never at the cost of correctness, stability, game quality or a needed check.

- Search before reading, and read the part you need. Don't reread what has not changed or redo research that is written down.
- Keep command output short: quiet flags, filters, `tail`. Read the failing lines, not the whole log.
- While working, test only what you changed (`cargo test -p ff-<crate>`, `check.py --since origin/main`). The full check runs on GitHub.
- Diagnose before changing. After two failed tries, rethink, and use a stronger model for it.
- Model: the everyday one for building, testing and plain debugging; the strongest only for hard architecture, rules, debugging and optimisation. Helpers only when they save more than they cost.
- Make the smallest change that does the job: reuse what is there, keep old saves loading, no unrelated refactoring, nothing built for later.
- After a change that moves a file, adds an entry point or finds a bug, update `docs/plan/MAP.md`.

## When the context is summarised

Keep: the goal, decisions made, files changed, what was checked and what is left.
