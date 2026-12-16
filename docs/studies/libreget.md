# LibreGet: how it was built, and what we can learn

dunkelherzmann asked on 2026-12-12: "Study how https://github.com/OpenSelena/libreget was coded not just what it has but how
it was built. What are we doing worse, same and better, what can we learn from LibreGet, from OpenSelena, from her
coding environment or skills. What can we adopt or adapt, copy or redo in our image."

**Studied:** LibreGet at commit `7b72a182` (2026-12-09), cloned read-only. None of its scripts, hooks or builds were
run. HDM (Herb's Download Manager) at `main` `e3bc134`. Paths marked "LG" are in the LibreGet clone; the others are in
this repo. Facts from outside the clone (OpenSelena's other repos, lintapple, SignPath, SmartScreen) came from a
separate research pass and cite their pages, seen 2026-12-12. **[O]** means read in code or git, **[I]** means
inferred, **[W]** means from the web.

**Licence:** LibreGet is GPL-3.0 (LG `LICENSE`) and HDM is MIT (`LICENSE`). **No LibreGet code can be copied into
HDM**, so every item below is *adapt* (take the idea, write our own) or *redo in our image*. lintapple and
mattpocock/skills are MIT and could be used as they are [W].

## Who and what it is

- LibreGet is a rename of **OmniGet** by tonhowtf. The first commit is `afe52b8e` (2026-02-12, by "Tonho"), and the
  rebrand merged as `fb94d3c4` on 2026-11-14 ("Libre rebrand") [O]. Since 2026-11-01 nearly all commits are by **IGECT**
  (186 of about 250), the only visible member of the OpenSelena organization [O; W: github.com/OpenSelena].
- OpenSelena has 9 public repos: libreget, open-nami (Rust TUI for backing up social profiles, MIT), open-omni (TS
  terminal downloader on yt-dlp and gallery-dl, MIT), libreget-extension, homebrew-tap, plugin repos. No dotfiles or
  skills repo is public [W].
- Product: a Tauri v2 + Svelte 5 desktop app plus Rust, about 310k Rust lines. It does media downloads through
  yt-dlp for about 20 named sites, courses, Telegram, torrents, and 158 small "tools" (LG `llms.txt`) [O].
- **Agents it uses:** Claude (50 commits carry a Claude or Cursor co-author line), Cursor, Google Antigravity (named a
  "Decider" in LG `docs/adr/0001-study-plugin-architecture.md:4`), CodeRabbit as the PR reviewer (LG `.coderabbit.yaml`),
  and Matt Pocock's agent skills (LG `docs/agents/triage-labels.md:5`) [O].

## 1. Worse, same, better (HDM against LibreGet)

### Where we are worse

1. **Clippy warnings never fail a check.** HDM: "warnings are left alone, so there is no `-D warnings`"
   (`scripts/check.sh:36-37`, `.github/workflows/build.yml:41-42,95-96`). LG keeps one baseline of warnings per OS and
   fails only on a *new* one, keyed by `crate|lint` so moving code can't fail it (LG `scripts/clippy-baseline.mjs:1-18`,
   `src-tauri/clippy-baseline.{darwin,linux,win32}.json`, `ci.yml:49-55`) [O]. So our warning count can only grow.
2. **The UI's rules are checked by judgment, not by a test.** LG runs lintapple on the rendered page for every UI
   change. It checks control size ≥ 28 px, gaps, contrast, accessible names, icon-button tooltips, allowed fonts and
   sizes, and banned marketing words, in light and dark at two window sizes. The count per route may only go down
   (LG `ui-policy.app.json`, `.agents/skills/ui-lint/SKILL.md:31-37`, `scripts/lint-ui.mjs`) [O]. HDM's rule
   "every control explains itself" and the even-spacing rule rest on the Designer's look at pictures [I: no test found
   walking every control for a label or hover text].
3. **The Windows installer isn't code-signed, on purpose** (`scripts/release.sh:10-11`). SignPath Foundation
   declined our request on 2026-11-26 and offered only a paid plan, which isn't wanted (`enhancements.md:322`,
   `docs/agents/checking.md:16`). `install-windows.ps1` gets past SmartScreen instead. LG's signing goes through the
   same Foundation (LG `.github/workflows/release.yml:189-252`) [O].
4. **Site coverage.** LG covers about 20 sites plus gallery-dl through yt-dlp, which it downloads and updates at runtime
   (LG `src-tauri/libreget-core/src/core/ytdlp.rs:1132-1139`, `dependencies.rs:139-143`). HDM handles YouTube and stream
   formats natively and nothing site-specific beyond that [O]. *This one is on purpose:* our rule is self-contained,
   with no tools fetched or found on PATH.
5. **Update signatures.** LG's updater checks a minisign signature (LG `src-tauri/tauri.conf.json:52-53`). Our
   self-update design leaves signatures out of the first version (`docs/self-update.md:53-55`) [O].

### Where we are the same

- Conventional commits, dependabot-style updates, CI on all three systems, a CLI, an MCP server, a MV3 extension,
  librqbit for torrents, UniFFI for Android [O].
- **Agent rules kept in the repo.** LG has `AGENTS.md` (99 lines), two repo skills, `docs/agents/` and one ADR. We have
  `AGENTS.md`, the spec and the shared `~/.agents` library [O].
- Both choose words deliberately. LG bans words like "seamless" and "delve" in UI text (LG `ui-policy.app.json:35-55`) <!-- humanize: ok -->
  and tells CodeRabbit to detect "slop" (LG `.coderabbit.yaml:13-15`). We have the humanizer check [O].

### Where we are better

1. **One engine everywhere.** HDM's desktop, CLI, MCP and Android all call `core/` (Android through `ffi/`). LG's
   Android has its own `libreget-mobile-core` with its own SQLite, and Telegram works through a shim
   (LG `android-native/crates/libreget-mobile-core/Cargo.toml:29`, `libreget-mobile-telegram/Cargo.toml:30`) [O].
2. **A deeper transfer engine.** HDM splits the largest remaining range between connections and takes mirrors
   (`core/src/segments.rs:1-6`). It checks resume with ETag, `If-Range` or a 32 KB overlap (`core/src/http.rs:383`,
   `SPECIFICATION.md:476-480`). It has a live token-bucket speed limit (`core/src/limit.rs:16-45`), per-host limits
   (`core/src/hosts.rs:36`) and checksum verification (`core/src/checksum.rs`). LG resumes with a plain
   `bytes=N-` and no validator (LG `direct_downloader.rs:491`, no `If-Range` in `http_fetcher.rs`). It retries 3 times
   (`direct_downloader.rs:19`) and has no byte-rate limit outside yt-dlp's `--limit-rate` (`ytdlp.rs:3569`) [O;
   the "no limiter" and "no checksum" points rest on greps].
3. **No pairing for the extension.** HDM uses native messaging with a list of allowed commands (`SPECIFICATION.md:1688`).
   LG opens an HTTP port on 127.0.0.1 (47720-47729) that the user pairs by hand with a token
   (LG `src-tauri/src/local_bridge.rs:2-8,69`) [O].
4. **Every change is reviewed and proved.** Each HDM change lands through its own PR with check.sh,
   the Reviewer, and the Adversary for "done" claims, all through `pr-land.sh`. LG works on `dev` and merges
   `dev` into `main` after green CI (LG `AGENTS.md:58-63`). It has 78 merge commits in 3,179 [O] and CodeRabbit is
   set to "chill" (LG `.coderabbit.yaml:5`) [O].
5. **Tests per line of code.** About 2,212 Rust tests in 310k lines (≈7 per 1,000 lines) against about 897 in 71k
   (≈13 per 1,000 lines). We also have mutation tests and egui picture tests; LG has neither in Rust [O; counts by
   grep, test code included].
6. **Every request is tracked.** HDM puts every request and bug in `enhancements.md` / `bugs.md` with a box per
   platform. LG uses GitHub issues with triage labels (LG `docs/agents/triage-labels.md`) [O].

## 2. What to learn

**From the product**
- **Prove crash safety with a real kill, not a simulation.** LG's queue write-ahead log is tested against a file
  that a real `SIGKILL` cut mid-record (LG `scripts/wal-kill9.py:1-15`, test
  `recupera_a_fila_de_um_arquivo_cortado_por_kill9_real` at `src-tauri/src/core/queue_wal.rs:483`). Its header says
  the older JSON rewrite "loses order and progress on kill -9" (`queue_wal.rs:1-8`) [O]. HDM's temp-file + fsync +
  rename (`core/src/transfer.rs:405-411`) already avoids torn files. The lesson is the *test*, not the WAL.
- **"It builds" and "it opens" are different questions.** LG's CI starts the built app on each OS, in normal and
  portable mode, and waits for a "main window created" log line (LG `scripts/smoke-test.mjs:1-24`, `ci.yml:140-200`).
  It added this after a portable mode merged without ever opening a window (#209 in its own words) [O].
- **Retry ladders that don't spend ordinary retries.** A 403 escalates headers without counting as a retry, and a 429
  isn't shown as "cancelled" (LG `direct_downloader.rs:109-117`, `http_fetcher.rs:414`) [O].

**From the person (IGECT / OpenSelena)**
- **The pace is huge, and so is the tidying after it.** There were 1,318 commits in February alone. Of all subjects,
  1,895 are `feat`, 568 `fix` and only 8 `test` [O: `git log` counts]. The ADR exists because 117k lines of UI had no
  backend and were hidden behind `false` flags (LG `docs/adr/0001…:9-12`) [O]. That is what feature-first work leaves
  behind. Our spec-first, one-PR-per-change way costs speed but avoids it.
- **Ratchets over clean-ups.** Both of LG's quality gates freeze today's count and fail only when it rises (clippy,
  UI lint). That makes a gate real from day one without a big clean-up first [O].

**From the environment**
- A **pre-commit hook that formats** and a pre-push hook that checks formatting (LG `.githooks/pre-commit`,
  `.githooks/pre-push`) [O].
- A **PR template asking "what changes for the user" and "how it was tested"**, with an AI-disclosure box
  (LG `.github/pull_request_template.md:1-18`) [O]. Ours: `pr-land.sh` asks for a plan.
- A **private `AGENTS.local.md`** for "pre-task retrieval and post-task writeback" (LG `AGENTS.md:93-96`). It is
  git-ignored, so its contents are unknown. It looks like our learning loop and memory, done by hand [I].

**From the skills**
- LG's own skills are small and mechanical: `ui-lint` maps each changed path to the exact check command
  (LG `.agents/skills/ui-lint/SKILL.md:19-29`) [O]. That table is a good pattern for our skills: a changed path leads
  to one exact command.
- Matt Pocock's `skills` (MIT) carry tdd, diagnosing-bugs, handoff, triage, to-spec, writing-for-agents and code-review
  [W: github.com/mattpocock/skills]. We have our own for each of these.

## 3. What to adopt, ranked

Cost is our work; none adds a paid service. All are *adapt* or *redo*, since LG is GPL-3.0.

**dunkelherzmann's decision (2026-12-12):** "Adopt 1 to 4 and 6, if 5 and 7 require signpath, discard them". Items 1-4 are <!-- humanize: ok -->
in `enhancements.md`, item 6 in Herb's AI Coding Setup. Item 5 is discarded. Item 7 needs no SignPath (minisign is a key
of our own) and costs nothing, so he adopted it too (10:46: "if 7 needs no signpath and doesnt cost money but helps <!-- humanize: ok -->
then add it to the board"): the crew's piece LG5, with its own tracker entry.

| # | What | How | Cost | The fault or loss it fixes |
|---|---|---|---|---|
| 1 | **Clippy warning ratchet**, one baseline per OS, keyed by crate and lint | Redo in check.sh and build.yml (a short script, a JSON baseline per OS) | One small PR | Warnings never fail anything (`check.sh:36-37`), so new ones go unseen. Today's count wasn't measured (see §4) |
| 2 | **A real kill -9 test of HDM's saved state** (queue.json, `.hdpart` state) | Redo as a Rust test: a child process saves in a loop, gets SIGKILLed mid-write, and the parent loads what's left | One small PR | The spec promises downloads come back as Paused after a crash or power loss (`SPECIFICATION.md:468-473`). No test kills a real process mid-save [I: grep found only `app_trash.rs:430`, a killed app's trash] |
| 3 | **A control audit in the window tests**: every button and field has a label and hover text, a minimum target size, no banned words in UI strings; a baseline that may only go down | Redo in egui_kittest via the AccessKit tree (lintapple is for web pages, not egui) | Medium: one test helper, then fixing what it finds | "Every control explains itself" is checked only by the Designer's eye. A missing hover text slips past until a picture shows it |
| 4 | **Start the built app up to its window** on each OS, then quit | Adapt: extend the existing `--self-check` runs, or add a run that waits for a "window created" log line, in build.yml for every PR | Small; about 1 min per OS on free runners | HDM already starts the built binary with `--self-check`: on the Mac in `scripts/test.sh:55-61` and `scripts/release.sh:105-110`, on Windows at release in `release-windows.yml:123`. But `--self-check` exits before the window code runs (`app/src/main.rs:110-112`), it doesn't run on Linux or on PRs, and the data-folder and window startup that follow are never run on a built binary [O]. A startup fault there would still reach a release |
| 5 | ~~Free Windows code signing through the SignPath Foundation~~ **Discarded** | n/a | n/a | dunkelherzmann, 2026-12-12: "Discard signpath, we tried this before and they rejected my request." SignPath declined on 2026-11-26 and offered only a paid plan (`enhancements.md:322`, `docs/agents/checking.md:16`) | <!-- humanize: ok -->
| 6 | **A path → command table in our check skills** | Adapt LG's `ui-lint` table: each changed path names the exact check to run | Minutes per skill | Agents pick the wrong or a too-wide check after a change |
| 7 | **minisign on updates** | Adapt into the self-update that ships (`app/src/update.rs`), as `docs/self-update.md:53-55` foresaw | Small, plus a key to guard on the Mac | A digest proves the file arrived whole, not that it came from us |

**Not proposed:** yt-dlp fetched at runtime (it breaks our self-contained rule); a localhost HTTP bridge with
pairing (our native messaging is better); a dev → main branch flow (it is weaker than our PR per change); CodeRabbit
(we have the Reviewer); SQLite in place of JSON (no fault in ours needs it); a plugin SDK (no request for one).

## 4. What I could not verify

- **HDM's clippy warning count today.** I didn't run clippy, so item 1's size is unknown.
- **What `AGENTS.local.md` holds.** It is git-ignored. The `claude-plugin/` and MCP docs that LG's README names
  returned 404 [W].
- **Whether "no byte-rate limiter" and "no checksum check" in LG are complete.** Both come from greps, not a full read.
- **Whether any HDM test kills a real process mid-save** outside the grep's reach (item 2). `app/tests/crash.rs`
  kills child processes, but only to test crash reports.
- **LG's PR review habits on GitHub** (review counts, merge times). I read only git history, not the GitHub API.
- **No public write-up** by the maintainers on how they build with agents was found [W].
