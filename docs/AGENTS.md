# Rules for people and agents writing modules

- First read `docs/PLAN.md`, `docs/SPEC.md` (especially §3, §5, §9, §10), `docs/DATA.md` and all of `crates/ni-core/src`.
- **Language.** Everything on the programming side is in English: code, identifiers, string literals in code (errors, logs, test and tool output), file and branch names, commit messages, documentation. Player-facing text lives only in `data/i18n/{pl,en}/` and `client/i18n/{pl,en}/`, complete in both languages, in natural language with correct diacritics. A new server error is written in English in Rust and gets a `[polish, english]` pair in `client/i18n/errors.json`.
- You share one working tree with others. Change only your own paths. Do not use `git stash`, `git reset`, `git checkout` on other people's files, or `git add -A`. Build and test only through `tools/build.sh <cargo arguments>` (one shared lock for the whole machine, a memory limit, `JOBS=4`); never bare `cargo`. The script picks the output directory itself: the main tree builds into `target/shared`, and every additional working tree (`git worktree`) into its own `<tree>/target/shared`, so code from different trees does not mix. In an additional tree call the main tree's script by its full path. Do not keep large files in `/tmp` (it is RAM).
- If `data/world` is not there yet, start with the code; the files will appear soon. Do not create them yourself.
- Realism before simplicity, but every mechanism must be visible to the player (through an event, `Explain` or a panel) and must affect other systems. Do not add a mechanism that nothing reads.
- No fixed random chances where a decision follows from motive, ability and circumstances. Randomness only from `ctx.rng`.
- Performance: the whole world (about 200 states, more than 600 regions) must compute a year in a few seconds. Measure in `--release`. Compute state data in parallel (`par_iter_mut` over `countries`) where it pays off; the result must not depend on thread order.
- Tests check behaviour, not implementation. Add the scenarios from the plan that concern your module. Tests should take under a minute.
- Names of people, firms and parties are fictional, and every person is named from the name culture of their own country (`data/people/cultures.json`). No sexual violence and no graphic descriptions of harm to children.
- Do not start further agents. Commit after every working stage, with the line `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- At the end: a short report on what works, what is simplified, numbers from tests and measurements, and what you need from other modules.
- **There are no comments in the code** (`//`, `///`, `#`, docstrings). Explanations go to `docs/`. `python3 tools/strip_comments.py --check` verifies it.
