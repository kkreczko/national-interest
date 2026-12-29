# National Interest

Turn-based grand strategy about running a state. Rust simulation server (`crates/`), Godot 4 client (`client/`), data in `data/`, tooling in `tools/`, documentation in `docs/`.

## Language

- Everything on the programming side is written in English: source code and identifiers, string literals in code (errors, logs, test and tool output), file, branch and scenario names, commit messages, pull requests, documentation and data keys.
- The conversation with the project owner is held in Polish.
- The game itself ships with a full Polish localisation next to the English one. Player-facing text does not live in code: it goes to `data/i18n/<lang>/` and `client/i18n/<lang>/`, and `pl` and `en` are always kept complete.
- Server error messages are English in code. Their Polish versions live in `client/i18n/errors.json` as `[polish, english]` pairs with `{}` wildcards; the client translates in both directions.
- Polish words that the simulation has to understand (laws written by the player in their own words, party programmes) are game content and stay, as data.

## Working rules

- No comments in code at all (`//`, `///`, `#`, docstrings). Explanations go to `docs/`. Check with `python3 tools/strip_comments.py --check crates client tools`.
- Build and test only through `tools/build.sh <cargo args>`, never bare `cargo`.
- Nothing without a cause. The game is a simulation, not a balanced game of coefficients and dice: every number and rule has a source, a fit to a named record, physics, or a mechanism it follows from. A number that is a choice lives in data with a mark (`docs/DATA.md`, "Marks of numbers"), never as a literal in code; one without a cause is marked `estimate` and is a debt to be paid. Realism goes before balance. A random draw never stands in for a mechanism. See `docs/PLAN.md`, "Nothing without a cause".
- Read `docs/AGENTS.md` before changing a module, and `docs/PLAN.md` for the work queue.
- When resuming the work on a machine or in a session that has not seen it before, read `docs/HANDOVER.md` first: it holds the owner's standing rules, the state of every open branch and the order of the queue.

## Commit messages

A message has to tell a reader who was not there what changed and why. Conventional commits, in English:

```
<type>(<scope>): <what changed, imperative, at most 72 characters>

* what was wrong or missing, as it showed in the game or the code
* how it was changed
* tests added or run, with the figures if something was measured
```

- Types: `feat`, `fix`, `refactor`, `perf`, `test`, `data`, `docs`, `build`, `chore`.
- Scope: the crate without `ni-` (`tech`, `economy`, `politics`, `nations`, ...), or `client`, `data`, `tools`, `docs`, `release`.
- The header names the thing in plain words: `fix(tech): stolen technology gave no progress on a breakthrough`, not a sentence of narration such as "Leaders answer ultimatums and an ally's call to war, and a refusal stands".
- The body is a list of points and may be long. A change of one line may have a header only.
- One commit, one change: a refactoring, a change of a rule and a change of data do not share a commit.

