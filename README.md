# bmo-project

The space one undertaking is carried on in. A project gathers links to what other BMO units keep — notes,
files, schedules, repositories, research and the rest — beside its own context, its project goal and short-term
goals, and its issues; it carries the workers its members declare for it, its repositories, its TODO queue in
bmo-job and one chat room in the receiver.

| Folder | Holds |
|---|---|
| `src/` | The service, and its console face |
| `client/` | The console bundle: the project screens, their words and their browser test |
| `tools/` | The tool an agent calls on a project, `tools/project/` |
| `tests/` | The service's one test harness |
| `docs/` | `design.md`, what the unit is; `api.md`, its boundary |
| `deploy/` | The generated user unit and holder line |
| `scripts/` | The generated removal script |

## Running it

`cargo run -- serve` answers on the address `settings.toml` names; `bmo-project health` exits 0 where the
service answers ready. A deployment's settings stand in `env/project.toml` under the data root.

## Licence

MIT, as `LICENSE` states.
