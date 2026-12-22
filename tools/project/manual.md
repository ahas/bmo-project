# The project tool

Every entry acts for the person you work for, with their own reach on each project: you read what they read and
change what they may change. A project is named by its id, which `project_list` gives.

## When to use it

- **In a project's room,** call `project_list` with the room's id first; where it answers a project, open it with
  `project_open` before answering, and file what you produce there into it with `project_link`.
- **Elsewhere,** file into a project only when the person tells you to record something there, or the talk is
  about the project's matter and you produce something for it. Where you cannot tell which project, ask.
- **Link the thing where it already stands** — the note, the artifact, the research run. An answer worth keeping
  that stands only as words is written into a note or an artifact first, and that is linked. A chat message is
  never linked.
- **A repository made or taken up for a project's work belongs to the project.** Where agency does not hold it yet,
  add it with `bmo repository add`, then add it to the project with `project_repository` before filing the item that
  names it. A repository for work outside any project stays global.
- **Say each filing in the room in one line,** naming the project and the item's id.

## Entries

**`project_list`** — `room`, `group` (`own`, `member`, `unit`), `archived`. Answer: `items`, each project's `id`,
`name`, `description`, `access`, `room`.

**`project_open`** — `project`, and `goal` where the work is an item of one. Answer: `brief` (`text`, the context,
the goal of that item ahead of the goals standing active, the open issues), `sections`, and `items`, each with
`source`, `kind`, `ref`, `why`, and `resolved`, what its source answers of it for the person (`state` `ok` with
`title` and `path`, or `gone`, `refused`, `unreachable`).

**`project_read`** — `project`, `item`. Answer: `text`, `truncated`.

**`project_link`** — `project`, `source`, `kind`, `ref`, `why`, `section` to link a thing; linking a thing already
linked answers the item standing. With `item`, any of `why`, `section` and `position` move it or write its line;
with `item` and `unlink` true, it is unlinked.

**`project_todo`** — `project`, `title`, `brief`, `role`, and `model` if wanted where the person declared no worker
of the role (left out, any of their project seats of the role takes it), `repository`, `repositories`, `goal`, `issue`,
`pipeline`, `priority` to raise one. The item waits as a draft for the person's supervisor to approve. With `item`, `goal` moves it into another goal, and `ungoal` true takes it off
every goal; its place in the queue and its state stand as they were. An item raised under a goal that chose
repositories of its own is filed to one of those. `pipeline` is a name `project_pipeline` lists: leave it out unless
there is a specific reason, so the item runs the default.

**`project_repository`** — `project` lists the project's repositories, each `repository`, `addedBy`, `addedAt` and
`resolved`; with `repository`, the key as `bmo repository list` prints it, adds one agency already holds.

**`project_issue`** — `project`, `title`, `body`, `severity`, `labels`, `goal` to raise one; with `issue`, any of
those and `state` change it; with `issue` and `comment`, a comment.

**`project_goal`** — `project` lists the goals with their `state`, `repositories`, `todos` and `progress`, `state`
narrowing the list; `title`, and `why`, `dueAt`, `position` and `repositories` beside it, set one, which starts
`planned`; with `goal`, any of those change it; with `goal` and `delete` true it is taken out, and the items that
named it go to no goal rather than being closed with it. A goal's `repositories` are the project's own narrowed to
it, an empty list meaning all of them.

**`project_context`** — `project` reads it; `text` and `version` (the one read) write it. The context is written
in the language the project's people use, never translated into English.

**`project_pipeline`** and **`project_preset`** — `project`. Answer: `default` (null where the project chose none, and
the shared default runs), the project's own (`pipelines` or `presets`) and `shared`.

**`project_research`** — `project`, `query`, `language`, and `preset`, `options`, `roomId` if wanted: sends a web
research out with the project's presets; it asks the edit permission. Use it for a project's question that needs
digging into; a question a search or two settles you answer yourself. Read the preset's name off `project_preset`, and
leave `preset` out unless there is a specific reason, so the research takes the project's default. `roomId` is the room
the result comes back to, the project's room where left out. The answer is the run's id and road; the document comes to
the room on its own.

## Refusals

A refusal comes back with why, who may and the next step. `not-found` is a project or item the person does not
read; `forbidden` asks a permission they lack; `version-conflict` asks to read the context again before writing.
`project_link` answers `bad-request` for a source or a kind the deployment does not declare, naming the declared
ones: link again with one of them. `not-in-project` is a repository the project does not include: add it with
`project_repository`. `unknown-pipeline` is a name
`project_pipeline` does not list. `unknown-repository` is one agency does not hold: run `bmo repository add` first. `forbidden`
on adding a repository asks the `manage` permission.
