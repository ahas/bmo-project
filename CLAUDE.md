# Working in this repository

This repository is bmo-project: the space one undertaking is carried on in, holding links to what other units
keep, its own context and goals, the workers its members declare for it, its repositories, its TODO queue
in bmo-job and its room in the receiver. `docs/design.md` states what the unit is and `docs/api.md` is the
boundary contract.

## Rules

- **A document is optional.** Where one is written, it states concise structural facts and goals only, as
  "feature A works through B"; an existing one that says far more may be cut down to that.
- **A project holds links, never copies.** What a linked thing is stays in the unit that keeps it, read through
  the source contract (`docs/api.md`, 「The source contract」); nothing of a TODO item is kept here.
- **This unit judges a project's permissions and nothing else's.** A link grants nothing: whether a reader may
  open a linked thing is its source's to judge.
- **Tests live in `tests/`,** one harness `tests/main.rs` over stand-ins of every unit the service calls; the
  tool's own in `tools/project/tests/`; checks: `bmo check`, which runs the testbed's Cargo format, lint and tests
  over the change, and the client's `bun run check`; the screens' browser test under `client/tests/browser/`,
  which `client/package.json` declares to the suite's browser lane.
- **The console face is bmo-console-face's,** and the bundle keeps to bmo-ui's console plugin contract: its screens
  call this unit's API through the console's relay and nothing else, and reach a source only through this unit.
- **`bmo-app.toml` is the one declaration.** `testbed.toml`, `install.toml`, the unit and the removal script are
  generated from it with bmo-app-sdk's `bmo-app-declare` and never edited by hand.
- **English only** in code, documents, tests and commits; Korean, Japanese and Chinese in the bundle's `ko`,
  `ja` and `zh-CN` words alone.
- **No personal data, no names of agents, owners or hosts** in code, documents or commits (`PERSONAL-DATA.md`).
- **Versions:** the set's, read off the git tags when a build is made, as bmo-chat's `docs/conventions.md`
  「Versions」 states; the manifests' version fields are placeholders that never move.
- Depend only on the shared crates this repository's manifests name and the base libraries: bmo-app-sdk's attach, service,
  settings, testing, tool and transport crates;
  other units through their documented APIs (`docs/api.md`, 「Calls it makes」), over HTTP on the road the
  transport gives them.
