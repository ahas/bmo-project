# The boundary API

Every route bmo-project answers, what it reads of attached services, the events it publishes, the calls
it makes and its settings. What a project is and why it stands so is `docs/design.md`; this document states the
boundary alone. The wire format is the platform's (bmo-chat `docs/conventions.md`): camelCase keys, times in epoch
milliseconds, ids as strings, a list `{items, more}` walked with `after` and `limit`, and a failure a non-2xx status
whose body is `code` (kebab-case), `error` (one English sentence) and, where the refusal has them, `whoMay` and
`next` — the application SDK's refusal shape.

## The control port

The service listens on the loopback at the address `env/project.toml` names (`[server] listen`), under
`Authorization: Bearer <…>`: one of two tokens, read with the headers beside it, or a unit's own key (「Who calls」):

- **The console credential** (`[console] token`), with `Owner-Key`, the reader's account, and `Owner-Role`,
  `administrator` or `member`, the headers the console sets on every call it relays. A key longer than 200
  characters, or a role of neither word, is refused 403 as one missing. The administrator reads every project and
  changes none of another's.
- **The service token** (`[server] token`), held by the units of the deployment that call this one; this unit's
  tool sends it where the tool host's key is refused. With `Holder-Name` it is an agent's call through the tool: the call acts for the account agency
  files that holder under, a supervisor's (`GET /supervisors/{holder}`) else a role agent's
  (`GET /role-agents`, the agent of that name), its `ownerAccount`, and the holder is who it says did what it
  writes; a holder agency files under no account is refused 403. With an `account` query instead it is a unit's
  call acting for that account. A holder agency files as a supervisor of one room (`boundRoom`) reads that room's
  project alone, every other being 404 `not-found`, and makes no project. With neither it acts for no person and reaches only `GET /health`,
  `POST /beats` and `POST /hooks/room-queue`.

A call with no credential is 401 `unauthorized`, and so is a wrong one where bmo-web is not named. A call the account's permission does not reach is
403 `forbidden`, naming the permission it needs in `whoMay`; a project the account does not read is 404
`not-found`, as bmo-work answers a work its reader does not read, so a project's existence is not told to one
outside it.

## Who calls

A bearer that is neither token is a unit's key, and bmo-web answers for it (`POST /callers/check`) with what the
unit's design (`relations.toml`, declared at each start under the project unit's own key) gives that key's unit:

| Routes | The key's unit holds | The person |
|---|---|---|
| `GET /health` | `viewer` on `project/health:root` | none |
| `GET /room-holdings/{room}` | `viewer` on `project/room-holding:root`, the receiver's line | none |
| the console face | `editor` on `project/console:root` | the face's own reading of the call |
| `POST /beats` | nothing: a key is 403 | none |
| `POST /hooks/room-queue` | `editor` on `project/hook:room-queue`, agency's line | none: the hook judges the ask's `account` on the project |
| `GET /events` naming no one | `viewer` on `project/stream:events`, the console's line | none: every event is sent |
| every other route, and `GET /events` naming anyone | on `project/screen:*`, `viewer` to read and `editor` to change | the account in `Owner-Key`, else the holder's in `Holder-Name`, else the `account` query |

- **A key naming a person is asked twice,** and both must hold: the unit's own line on the object, and the
  person's right, which bmo-web judges with whether the unit acts for them (`act_for`).
- **A key naming no person is never the platform:** a route of a person refuses it, as it does an account that is
  no account id. What the person holds on a project is judged as for any caller. The one exception is
  `GET /events`: a call with no `Owner-Key`, `Owner-Role` or `Holder-Name` header and no `account` query is judged
  on the stream itself; one sent empty still names, and is refused.
- **A tool's call also names its round:** `Round-Room`, the room the call's round answers, and `Round-Message`,
  the message it is made for, or with none named `Round-Messages`, the numbers of every message the round holds,
  comma separated, which only records who asked. No other call's are read. Where that room's program serves several rooms
  (「Linked rooms」), what the caller holds on the project room's project is no more than each account the
  receiver answers as speaking there, or the named message's alone, holds. A word of nobody who can be named, and a
  room the receiver carries no round in, hold nothing. A call the account alone would pass is refused 403
  `forbidden`, its `next` naming `message`. Raising a TODO item (`POST /projects/{projectId}/todos`) is the one
  call judged on the account alone, whoever else speaks.
- **`Owner-Role` is read only from the console's key,** the one holding `editor` on `project/console:root`; a
  call of that key naming its reader in `Owner-Key` is the console's call.
- **A refusal** is 403 `forbidden`, for a key bmo-web does not know or without the relation; 503
  `access-unchecked` where bmo-web gives no answer.

## Codes

Every code the service answers, with its status:

| Code | Status | Means |
|---|---|---|
| `bad-request` | 400 | The body or the query is not the shape the route takes |
| `unauthorized` | 401 | The credential is missing or wrong |
| `forbidden` | 403 | The caller reads the project but its permission does not reach this |
| `no-route` | 404 | No route answers this method and path |
| `not-found` | 404 | Nothing stands at the key the path names, or the caller does not read the project it is in |
| `not-installed` | 404 | No pipeline service is installed here (「Pipelines」), or the source a call needs is not attached |
| `bad-effort`, `bad-instructions`, `road-not-supplied`, `instructions-withheld`, `agent-extensions-withheld`, `app-refused`, `changed-meanwhile` | 422, 422, 409, 403, 403, 422, 409 | agency's refusal of a room's settings, in its own sentence (「A supervisor's settings in a project」) |
| `name-taken` | 409 | A supervisor in the project's room is already called that |
| `room-bound` | 409 | The receiver's refusal to seat a supervisor of another room, in its own sentence |
| `own-supervisor` | 409 | The supervisor is the project's alone: it is deleted, never only taken out |
| `not-room-leader` | 403 | The receiver's refusal to link a room the caller does not govern, in its own sentence |
| `private-room` | 403 | The receiver's refusal to change another account's private room, in its own sentence |
| `room-held`, `linked-room-archived`, `room-linked`, `same-room`, `program-room-linked`, `program-room-differs` | 409 | The receiver's refusals of a link or its removal, each in its own sentence (「Linked rooms」) |
| `no-shared-supervisor` | 422 | No supervisor answers both in the room to link and in the project's |
| `no-pipeline`, `pipeline-invalid`, `pipeline-exists`, `default-pipeline`, `pipeline-in-use` | 404, 400, 409, 409, 409 | bmo-pipeline's refusal, in its own sentence |
| `unknown-agent` | 422 | A pipeline's node naming an agent that is no worker of the project; `nodes` holds the keys of those at fault |
| `version-conflict` | 409 | A write made from behind the stored version |
| `default-worker` | 409 | A copy taken off by hand while its member is in the project |
| `too-large` | 413 | A text or a picture past its limit |
| `archived` | 422 | A write on an archived project |
| `owner` | 422 | A lower permission for the owner of a person's project |
| `owning-unit` | 422 | The owning unit taken out of its project |
| `other-company` | 422 | A person or a unit outside the owner's company |
| `not-a-member` | 422 | A person named who does not hold what the change needs |
| `unknown-repository` | 422 | A repository agency does not hold |
| `not-in-project` | 422 | A repository that is not one of the project's |
| `project-ambiguous`, `room-of-project` | 422 | The `room-queue` hook's refusals of a filing whose project is not settled, or names another than its room's (「The room-queue hook」) |
| `unknown-goal`, `unknown-tag` | 422 | A goal or a tag that is not the project's |
| `duplicate-tag` | 422 | A tag name the project already holds, whatever its case |
| `not-in-goal` | 422 | A repository the goal does not concern |
| `goal-done` | 422 | An item not ended put under a done goal |
| `goal-needed` | 422 | An agent raising an item with no `goal`; `next` lists the goals open and how to choose one |
| `placed-by-person` | 409 | An agent moving an item a person placed, with no `asked` |
| `no-text` | 422 | A source's thing that has no text to read |
| `failed` | 500 | The service failed |
| `unreachable` | 502 | A unit the call needed is not named, did not answer, or answered 5xx |
| `unavailable` | 503 | The service is not ready to answer |
| `access-unchecked` | 503 | bmo-web did not answer what a unit's key may reach |

## Rooms named

| Method | Path | Does |
|---|---|---|
| GET | `/room-holdings/{room}` | `rows`: how many projects name the room, asked before it is given another number |

The attachment fills `receiver/room-holder` (bmo-app-sdk's `docs/slots.md`).

## Health

| Method | Path | Does |
|---|---|---|
| GET | `/health` | `ready`, `reason` (null when ready), `version` |

The service is ready once its store is open. The units it calls are no part of its readiness: a call that needs
one answers for itself, and the beat finishes what an unanswered call left (「The beat」).

## The console face

The service serves its console face through bmo-chat's `bmo-console-face`: the manifest the console reads (its
name `project`, its screen path `/project`, the `member` role, the owner key and the sidebar count at
`/projects/rooms`), the bundle built into
`[console] folder`, and the guard it lays over the routes the screens call, which holds a call carrying the console
credential, or the console's own key (「Who calls」), to the manifest's role and owner key. The face takes that key
where bmo-web is named, and the service token is then 403 `forbidden` on the face's own routes. `GET /events`
stands outside the guard. With no console credential set, or no bundle built, the face is
not served and the routes stand without it. `bmo-project console-reach` prints how a console reaches the service.

At the sidebar count's address the console also asks where a room it is opening stands: `?room=` answers `{place}`
(「Projects」), and the console opens `place` instead of the room, the address's query kept.

## Projects

| Method | Path | Does |
|---|---|---|
| GET | `/projects?group=&archived=&room=&source=&kind=&ref=&after=&limit=` | The projects the caller reads, newest changed first — `{items, more}`; `source`, `kind` and `ref` together answer those linking that thing alone, a part of the three alone 400 `bad-request`; `group` is `own`, `member` or `unit` to read one group alone; `archived=true` answers the archived ones instead of the live; `room` answers the one whose room it is, or whose room it is linked to (「Linked rooms」) |
| POST | `/projects` | Makes a project: `name`, `description?`, `icon?`, and `unit?`, the organisation unit that owns it, a person's project where it is left out — 201 the project, its room and its members there `pending` until made (「What stands up with a project」) |
| GET | `/projects/last-talked` | The live project the caller reads and has not hidden whose room spoke last, `{project, talkedAt}`, both null where none has spoken or the receiver does not answer |
| GET | `/projects/talks?project=` | The newest conversation message of the room of every project the caller reads, live, archived and hidden alike, or of `project` alone — `{items: [{project, at, message}], more}`, `more` false; a project whose room holds none, or one the caller does not read, has no item. `message` is the receiver's `{words, carried}`, null where the caller's account is not in the room or the round is shared with others. 502 `unreachable` where the receiver does not answer. Nothing of a message is kept here |
| GET | `/projects/rooms?room=` | `{unread: 0, rooms}`: the room of every live project the caller reads and has not hidden whose room is made, which the console counts the reader's unread messages in for the sidebar. With `room`, `{place}` alone: `/project/<id>` of the project whose own room it is, live or archived, hidden or not, where the caller reads it, else null; a linked room names none (「The console face」) |
| GET | `/projects/marks` | The caller's own marks — `{items: [{project, pinned, hidden, position}], more}`, `more` false; `position` orders the caller's pinned projects, smaller higher, and is null where one is not pinned |
| PUT | `/projects/{projectId}/marks` | Sets the caller's own marks: `pinned`, `hidden`, `position?` — 200 the mark as kept; a pin with `position` left out keeps its place, a new one stands last, and a project not pinned holds none; `read`, an archived project too. No one else's list changes and `changedAt` stands; a hidden project is still listed by `GET /projects` |
| GET | `/projects/{projectId}` | One project |
| PATCH | `/projects/{projectId}` | Changes `name`, `description` or `icon` as a merge patch — 200 the project; `manage` |
| GET | `/projects/{projectId}/picture` | The picture's bytes under their media type, with `nosniff`, kept by a browser for a year, so a screen asks with `?v=<pictureAt>`; 404 `not-found` where the project has none; `read` |
| PUT | `/projects/{projectId}/picture` | Puts the picture: the body is the image file's own bytes, at most 5 MiB (413 `too-large`), a PNG, JPEG, GIF or WebP by its first bytes (400 otherwise; SVG can carry script), and hands it to the project's room as the room's picture — 200 the project; `manage` |
| DELETE | `/projects/{projectId}/picture` | Takes the picture away, from the project's room too — 200 the project; `manage` |
| POST | `/projects/{projectId}/archive` | Archives it — 200; `manage` |
| POST | `/projects/{projectId}/restore` | Restores it — 200; `manage` |
| POST | `/projects/{projectId}/handover` | Hands a person's project to another member: `to`, an account — 200; the owner alone |
| DELETE | `/projects/{projectId}` | Deletes a project whatever it holds — 204; the owner alone. Its items go with it; its jobs, TODO items, room and workers are ended after (「What stands up with a project」) |

A project is `id`, `name` (1 to 120 characters), `description` (at most 1,000), `icon` (at most 16 characters,
empty for none), `owner` (`{kind: "person", account}` or `{kind: "unit", unit}`), `access` (what the caller holds:
`owner`, `manage`, `edit` or `read`), `room` (the room's id in the receiver, null while pending), `queue` (the queue's
name in bmo-job), `standing` (each of `room`, `queue` and `members` as `ready` or `pending`), `createdAt`,
`changedAt`, `archivedAt` (null while live), `pictureAt` (when the picture was last put, null where it has none) and
`color` (the colour of its face: `red`, `orange`, `amber`, `emerald`, `teal`, `sky`, `violet` or `pink`) and
`offers` (`pipelines`, whether the service keeping them is installed).

A unit's project is made only by a member of that unit (403 otherwise); a unit outside the caller's company is 404.
An archived project answers every write to it but `restore` with 422 `archived`; a reader's own marks are no
write to it.

### What stands up with a project

Making a project writes it at once and answers it; its room in the receiver and its members there are made by
the same request where the receiver answers, and otherwise by the beat. Its queue in bmo-job stands with the
first item raised into it, as every queue of bmo-job does, under the name `project-<projectId>`. `standing` says
which are still to be made; the screen shows a pending room as being made, never as missing.

The receiver lets an account in or out of a room, renames and archives it on the word of one that governs it, so
every such call names, as `by`, the account that made the project, whose supervisor the room names from its
making. The room is made with that account's supervisor, found among agency's supervisors by its owner account,
and the account as its first member.

The room is marked as held by this unit, so the receiver refuses a person its removal, and that mark and the
removal name no account. Deleting a project leaves these steps to the beat, the first taken in the same request:
the queue is paused, agency's running jobs on its items are stopped, every item of the queue not ended is closed as
`dropped`, the room is marked held once more and removed, a room already gone being done, what agency keeps of the
room's settings is removed, and so are the workers.

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/room/supervisors` | The supervisors standing in the room, each a supervisor with `removable`, whether the caller may take it out — `{items, more}`, empty while the room is being made; `read` |
| GET | `/projects/{projectId}/room/supervisor-choices` | The supervisors the caller owns, an administrator's call included, to bring into the room — `{items, more}`; `edit` |
| POST | `/projects/{projectId}/room/supervisors` | Brings a supervisor into the room: `supervisor`, its name — 200 the room's `supervisors`; `edit` |
| DELETE | `/projects/{projectId}/room/supervisors/{supervisorName}` | Takes a supervisor out of the room — 200 the room's `supervisors`; its owner, or `manage` |

A supervisor standing in the room also carries `apart`, the names of what the project sets apart for it
(「A supervisor's settings in a project」), `own`, whether it is the project's alone, and `resting`, whether it
rests there because its maker left the project. One of its own is never `removable`, and the choices leave out
every supervisor of one room.

A supervisor is `name`, `label` (its name where agency gives none), `icon` (agency's icon name, or null) and
`owner`, whose it is: `{kind: "person", account}`, `{kind: "unit", unit, name}` with the unit's name as bmo-web
gives it, or null where agency answers no owner or no such supervisor. The room's own list is the receiver's, and
each name in it is read against agency's every supervisor, on the deployment's own call, which reaches every row;
the choices are those of agency's every supervisor that the caller owns. A supervisor's owner is the person it is
filed under, or a head of the unit it is filed under or of a unit above it. A name the receiver does not know is
404 `not-found`. Where agency does not answer, the room's list is 502 `unreachable`; a supervisor agency holds no
row of stands by its name alone. Where bmo-web cannot tell whether the reader heads a supervisor's unit, that
supervisor is neither `removable` to them nor among their choices.

The room keeps a program of its own, so its turns run in sessions apart from the ones its supervisors answer their
other rooms in: the room is set to it as it is made and again whenever a supervisor is brought in, which covers a
room made before. The room's brief is the project's goal guide: the project's name and id; each goal `active`, then
`planned`, with its title, id, state and the first 160 characters of its `why`; the five goals done last, title and
id; how an item is placed under a goal; and, where the project holds tags, each one's name, id and the first 160
characters of its description with how one is put on an item. It carries no count of items. The room is handed it as it is made, as
the service starts, whenever a supervisor is brought in, and whenever the project's name or description changes or
a goal is set, changed or deleted or a tag is made, changed or deleted. Neither call fails the request it follows: one the receiver does not take is
logged, and the room goes on on the shared program, or on the brief it was last handed.

### A supervisor's settings in a project

Agency keeps what a room lays over a supervisor's own settings (its `docs/api.md`, 「own-room-settings」), and
judges what the person and the supervisor's owner may use. This unit takes the four calls below from a person
holding `manage`, never from an agent, for a supervisor standing in the room, else 404 `not-found`; each goes to
agency with the person as `Owner-Key`, its body and answer as they are. Agency's refusals named under 「Codes」
keep their code and sentence.

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/room/supervisors/{supervisorName}/settings` | Each setting with the supervisor's value, the one in use and where it comes from |
| GET | `/projects/{projectId}/room/supervisors/{supervisorName}/settings/models` | The models and efforts the room may be given |
| PATCH | `/projects/{projectId}/room/supervisors/{supervisorName}/settings` | Sets the fields named, null giving one back to the supervisor — 200 the settings |
| DELETE | `/projects/{projectId}/room/supervisors/{supervisorName}/settings` | Gives every setting back to the supervisor — 204 |

Taking a supervisor out of the room and deleting the project remove what agency keeps, the beat trying again where
agency does not. A supervisor brought in that did not stand in the room has it removed first, and is not brought in
where that fails.

### A project's own supervisors

A supervisor of the project's room alone, which agency keeps (its `docs/api.md`, 「room-supervisors」) and judges
what it may be given. This unit takes these calls from a person holding `manage` on the live project, never from
an agent, and for a supervisor the project holds, else 404 `not-found`. Each goes to agency with the person as
`Owner-Key`, its body and answer as they are, but for `room`, which is always the project's. Agency's refusals named
under 「Codes」 keep their code and sentence. A `label` that is the name, the label or an alias of another supervisor
of the room is 409 `name-taken`.

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/own-supervisors/choices` | The models, skills, MCP servers and capabilities the caller may choose |
| POST | `/projects/{projectId}/own-supervisors` | Makes one, the caller its owner, and seats it in the room — 201 agency's answer |
| GET | `/projects/{projectId}/own-supervisors/{supervisorName}` | Its settings |
| PATCH | `/projects/{projectId}/own-supervisors/{supervisorName}` | Changes the fields named |
| DELETE | `/projects/{projectId}/own-supervisors/{supervisorName}` | Removes it, its memory and settings with it — 204 |

It rests in agency while the project is archived or its maker is out of the project, and while its maker is out it is
also turned off in the room; only what was turned off for that is turned on when the maker returns. Removing one,
alone or with its project, goes through the receiver with `forgetBrain` and `force`. Seating, resting and removing
are each a step the beat takes again until it holds (「The beat」); one agency no longer holds is dropped here.

### Linked rooms

A room that stands already is linked to a project's room, and the project's session answers it. The receiver keeps
the link and this unit reads it there, keeping none of it.

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/linked-rooms` | The rooms linked to the project's room, each `id` and `title` — `{items, more}`, empty while the room is being made; `manage` |
| PUT | `/projects/{projectId}/linked-rooms/{roomId}` | Links the room, for a caller who also governs it — 204; `manage`, on a live project |
| DELETE | `/projects/{projectId}/linked-rooms/{roomId}` | Takes the link away, whether or not the caller governs the room — 204; `manage` |

A room is linked only where a supervisor answers both in it and in the project's room. The receiver is handed a
brief that names the project by its id alone, since the room's readers see it.

A tool's call links or unlinks only where its round answers its own person and nobody else, or the message it names
is that person's.

## Members and units

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/members?after=&limit=` | Every person who holds a permission on the project, with how — `{items, more}` |
| PUT | `/projects/{projectId}/members/{account}` | Sets a person's own permission: `permission` (`read`, `edit`, `manage` or `none`) — 200 the member; `manage` |
| DELETE | `/projects/{projectId}/members/{account}` | Takes a person's own permission away, leaving what their units give — 204; `manage`, or the person themself |
| GET | `/projects/{projectId}/units` | The joined units, each `unit`, `name` and `permission` |
| PUT | `/projects/{projectId}/units/{unit}` | Joins a unit, or changes its permission: `permission` — 200; `manage` |
| DELETE | `/projects/{projectId}/units/{unit}` | Takes a unit out — 204; `manage`, or a head of that unit |

A member is `account`, `permission` (the one they hold), `own` (the permission set for them, `none`
taking them out, or null where none is set) and `via` (the joined units that reach them). The permission a person
holds is their own where one is set, else the highest of the units that reach them, where a unit reaches its
members by home unit or post and the members of every unit below it (`docs/design.md`, 「Who owns a project」).
The owning unit of a unit's project cannot be taken out (422 `owning-unit`); the owner of a person's project holds
`owner` and cannot be given a lower one (422 `owner`). A person or unit outside the owner's company is 422
`other-company`.

Every change here is carried to the room's members in the same request (「Calls it makes」); one the receiver
does not answer leaves `standing.members` `pending` until the beat carries it.

## The context

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/context` | The context: `text`, `version`, `writtenBy`, `writtenAt` |
| PUT | `/projects/{projectId}/context` | Writes it: `text`, `version` (the one it was written from) — 200; `edit`; 409 `version-conflict` answering the current one where another was written since |
| GET | `/projects/{projectId}/context/versions?after=&limit=` | Its earlier versions, newest first — `{items, more}` |

The text is plain text in the line grammar, at most `[project] max_context_chars` characters (413 `too-large`).

## Goals

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/goals?state=` | The goals in their order, every state where `state` names none — `{items, more}`; `read` |
| GET | `/projects/{projectId}/goals/{goalId}` | One goal as the list answers it — 200; `read` |
| POST | `/projects/{projectId}/goals` | Sets one: `title`, `why?`, `dueAt?`, `position?`, `repositories?` — 201; `edit` |
| PATCH | `/projects/{projectId}/goals/{goalId}` | Changes `title`, `why`, `dueAt` (null takes it off), `position`, `state` (`planned`, `active`, `done`) or `repositories` (the whole list; an empty list means all of the project's) — 200; `edit` |
| DELETE | `/projects/{projectId}/goals/{goalId}` | Takes the goal out — 204; `edit` |

A goal is `id`, `title`, `why`, `dueAt` (null for none), `state`, `position`, `setBy` (a person's account or an
agent's name), `setAt`, `repositories` (the project repositories it concerns, empty where it concerns all of them),
`todos` (the TODO items naming it, each `itemId`, `title`,
`state` as bmo-job holds them and `tags`, the ids of the tags on it) and `progress` (`done` and `total`, counted from those states). An item names the
goal it belongs to with its `goal` label (「The TODO queue」).

The project's goals are bmo-job's, in the list of the scope `project:<projectId>` (bmo-job's `docs/api.md`,
「Goals」). This unit judges the project's permissions over them and keeps none: each answer reads them from
bmo-job, and a bmo-job that does not answer is 502 `unreachable`, never an empty list. `progress` counts every
item of the list naming the goal. `state` is a member's or an agent's word about the outcome and never follows from
the counts: setting `done` while items stand answers the goal as it now is, and the screen counts what was left
standing before it asks. An item whose label names a goal the project no longer holds reads under `미분류` (「The
TODO queue」).

A project that held goals in this unit's store has each one written to bmo-job under its own id, with every value,
and read back (「The beat」). Until all of them read the same, each request that reads or writes the project's goals
tries that first and answers 502 `unreachable` where it does not hold. The old rows stay and are not read again.

Setting or changing a goal with a `repository` the project does not hold is 422 `not-in-project`, and a repository
that leaves the project leaves every goal's choice (「Repositories」). Taking a goal out 404s where it is not the
project's, changes nothing else, and leaves every item that named it standing under `미분류`.

### Goals of the global queue

The same goals with no project, of the caller's own list in the global queue:

| Method | Path | Does |
|---|---|---|
| GET | `/goals?state=` | As the project's list, over the account's own list |
| GET, PATCH, DELETE | `/goals/{goalId}` | One goal of that list, 404 for any other |
| POST | `/goals` | Sets one in that list |
| GET | `/unsorted` | The account's unfinished items standing under no goal |
| PATCH | `/todos` | Moves `items` to `goal`, or to none, as `/projects/{projectId}/todos` does |
| GET | `/tags` | The tags of the account's own list, as bmo-job answers them — `{items, more}` |

Each call goes to bmo-job as the account (`Acting-Account`), and bmo-job judges what that person sees and may
change: this unit hands on the account, the name that set a goal and whether a person decided a move, and checks no
repository a goal names. A supervisor of one room, and a round holding words of anyone but the account, are refused
403 `forbidden`.

## Tags

| Method | Path | Does |
|---|---|---|
| GET | `/projects/tags` | The tags of every project the account reads, archived ones too — `{items, more}`, each `project`, `name` and `tags`, `more` false |
| GET | `/projects/{projectId}/tags` | The project's tags in their order — `{items, more}`; `read` |
| POST | `/projects/{projectId}/tags` | Makes one: `name`, `description?`, `color` — 201; `manage` |
| PATCH | `/projects/{projectId}/tags/{tagId}` | Changes `name`, `description`, `color` or `position` — 200; `manage` |
| DELETE | `/projects/{projectId}/tags/{tagId}` | Deletes it, taking it off every job — 204; `manage` |

A tag is `id`, `name` (1 to 40 characters, unique within the project ignoring case, else 422 `duplicate-tag`),
`description` (at most 500 characters), `color` (`red`, `orange`, `amber`, `emerald`, `teal`, `sky`, `violet` or
`pink`, else 400 `bad-request`) and `position`. An id the project no longer holds is left out of every `tags` an
answer carries.

## Jobs

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/jobs` | The jobs working the project's TODO items, those among agency's running jobs and its newest 500 — `{items, more}`; `read` |
| PUT | `/projects/{projectId}/jobs/{jobId}/tags` | Sets the tags on a job: `tags`, the whole list — 200 the job; `edit`; 404 `not-found` for a job that is not the project's |

A job is `id`, `itemId` (both as text), `title` (its item's), `goal` (its item's goal, null where the item names none the project
holds), `state` (`starting`, `running`, `reviewing`, `ended` or `stopped`), `roleName`, `startedAt`, `endedAt` and
`tags`. The jobs are read from agency at each answer, its running ones and its newest 500, and those of an item of
the project's queue are kept; an ended job older than that page is not answered.

## Items and sections

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/items?section=&source=&kind=&after=&limit=` | The project's items in their sections' order and their own — `{items, more}` |
| POST | `/projects/{projectId}/items` | Links one thing: `source`, `kind`, `ref`, `why?`, `section?` — 201, or 200 with the item as it stands where the thing is already linked; 400 `bad-request`, naming the offered kinds, where no such `source` is attached or it offers no such `kind`; `edit` |
| PATCH | `/projects/{projectId}/items/{itemId}` | Changes `why`, `section` or `position` — 200; `edit` |
| DELETE | `/projects/{projectId}/items/{itemId}` | Unlinks it — 204; `edit` |
| GET | `/sources` | The attached services that offer links, for the screen — `items`: each `name` (the key its items carry as `source`), `label` (the service's name by language), `icon` and `kinds`, each `kind`, `name` (by language), `icon` and `tab` |
| GET | `/sources/{source}/find?kind=&q=&limit=` | The caller's things of `kind` matching `q`, as the source finds them for the caller (「The source contract」); a refusal of the source's own is answered as this unit's refusal of the same standing, so a screen names the service that refused it rather than one that did not answer |
| GET | `/projects/{projectId}/open` | What an agent opening the project is handed: `brief` (「The turn's brief」), `sections`, and `items`, each item with `resolved`, what its source answers of it for the caller (「The source contract」), `{state: "refused"}` where its source refused the read, `{state: "absent"}` where its source is not attached, or `{state: "unreachable"}` where it does not answer; with `owner`, the label of the project's owner record; `read` |
| GET | `/projects/{projectId}/items/{itemId}/text` | The item's thing as plain text, as its source reads it for the caller: `text`, `truncated`; 422 `no-text` where it has none, 403 where the source does not open it to the caller; `read` |
| GET | `/projects/{projectId}/sections` | The sections in their order |
| POST | `/projects/{projectId}/sections` | Adds one: `name`, `position?` — 201; `edit` |
| PATCH | `/projects/{projectId}/sections/{sectionId}` | Renames or moves one — 200; `edit` |
| DELETE | `/projects/{projectId}/sections/{sectionId}` | Removes one; its items stand in none — 204; `edit` |

An item is `id`, `source` (the unit's key), `kind` (the source's own word), `ref` (the id the source knows the thing
by, as the source gave it), `why`, `section` (a section's id, or null), `position`, `addedBy` and `addedAt`. It
carries nothing of the thing; a reader resolves it from its source (「The source contract」). One thing is linked
once a project: a second link of the same `source`, `kind` and `ref` answers the first.

## Workers

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/workers?member=` | The project's workers, or one member's — each `agent`, `role`, `account`, `copiedFrom` (the global seat it is a copy of, null for a declared one), `label` (the name agency shows the agent by, its key where agency answers none), `rest` (whether its seat rests, the project's own switch), `overrides` (the settings of a copy the project set itself, empty where agency answers none) and `mine` (whether it is the reader's); a copy agency no longer holds is left out |
| POST | `/projects/{projectId}/workers` | Makes the caller a worker for the project: `role`, and `settings` the new agent is made with — 201; `edit`. Its seat is placed in this project's queue and starts working, resting only once a member rests it |
| DELETE | `/projects/{projectId}/workers/{agent}` | Takes a declared one off — 204; its member, or `manage`; 409 `default-worker` for a copy |
| PATCH | `/projects/{projectId}/workers/{agent}` | Sets whether the worker rests (`rest`) and hands settings back to the global seat's values (`follow`, a list of setting names, the agent's own member alone — 403 for another; agency is asked with that member's `Owner-Key`); one of the two at least, else 400. Resting stops its asking for this project's items of its own alone; a job named for it is still launched on it — 204; `edit` |

A worker is an agent this unit makes in agency for its member and for this project alone, declared or copied. A
declared one is made on agency's
`POST /role-agents`, acting for the member — the member's account in `Owner-Key` — with the `role` and the
`settings` the call gives (agency's own fields, such as `provider`, `model` and `effort`) and `place` the project's own queue, so
its seat takes this project's runs and no other's (agency `docs/role-agents.md`, 「The place a seat belongs to」) —
the member's items of its role carry its key in their `agent` label — and files it under
the member's own account, judges its roads against the credentials that member may use, holds it to the policy's
number of one role's agents a person may have, and answers its refusal, which this unit carries as 400. An agent
this unit did not make is never declared here, so nothing this unit switches off or removes is one the member keeps
for other work. The agent's settings are changed on agency's own routes by its member alone.

A copy is made on agency's `POST /role-agents/{agentName}/copies`, acting for the member, with `place` the
project's queue: one for each switched-on agent of the member's own whose `place` is `todo` and that is no
declaration (`GET /role-agents`). Copies are made when the project is made or restored, when its members change and
on the beat's members period; one agency no longer holds is made again, and an archived project makes none.
A copy whose source agency removed goes with it: agency removes the copy (once its run ends), and this unit, reading
its own rows before agency's list, takes a copy agency's list no longer holds out of the list and, on the next
`worker-copies` step, relabels the open items naming it and deletes its row.

A seat whose place use is off is not the project's to place: agency refuses its copy with 409
`place-use-off`, which this unit takes as a seat to skip rather than a failure, so the rest go on copying and the
`worker-copies` step holds. A copy already standing takes no work once its source's place use is switched off
(agency switches it off with it), and a restore passes over such a copy (and one whose source is gone, 409 `source-removed`), leaving it off while it switches the rest
on.

Taking a declared worker off, a member leaving the project, or the project being deleted asks agency to remove the
agent,
under this unit's key, else the service token, as the deployment's own call. Agency refuses that while the agent carries a run (409),
and the beat removes it once the run ends. Before it is removed, every open TODO item of the project naming it
is labelled anew: with another worker the member declared for the same role where they have one, else with its
`role` and the `model` the worker ran (none where it named no road), so it takes a free project seat rather than
failing at its launch.

The project's queue is served by its own seats alone, agency's rule for a project queue; a member sets nothing up
to have their items worked, their copies standing for them.

Archiving a project switches its workers off (`PATCH /role-agents/{agentName}` with `enabled` false, and for a copy `own: ["enabled"]` in the same request, so it never switches a copy on), which is
another thing than resting one: a seat switched off takes no run at all, while a seat at rest still takes the run
named for it. A copy's own switch is noted first (`follow`, `on` or `off`, kept until the restore): a restore
sends a copy that followed its source `follow: ["enabled"]`, switches one set on back on, and leaves one set off
off; any other worker is switched on.

## Repositories

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/repositories` | The project's repositories, each `repository`, `addedBy`, `addedAt` |
| PUT | `/projects/{projectId}/repositories/{repository}` | Includes one — 200; `manage`; 422 `unknown-repository` where agency's store holds none of that name, with `next` naming `bmo repository add` and `bmo/project_repository` |
| DELETE | `/projects/{projectId}/repositories/{repository}` | Leaves it out — 204; `manage` |

Leaving a project out takes the repository out of every goal's choice (「Goals」) as the same request, and an item
that named it as its own keeps standing with the name no longer one of the project's, which is bmo-job's record of
what the work was filed to.

## Choices

| Method | Path | Does |
|---|---|---|
| GET | `/choices/{kind}?q=&role=&limit=` | What the caller may choose of one kind for a project's screen, matching `q` — `{items, more}` |

A choice is `value`, the word the route it is handed to takes, `label`, what a person reads, and `description`, a
line under it or null. Every kind is read for the caller and no one else, as the unit that keeps it answers them:

| Kind | Read from | `value` | What the caller sees |
|---|---|---|---|
| `people` | bmo-web's people search, as the caller | the account | the people of their company the search finds, each read by their name with their organisation and job title as the line under it; the words typed match the account as readily as the name, so a person is still found by the sign-in name |
| `units` | bmo-web's units, walked down from the caller's company | the unit's id | every unit of the caller's company, with the units above it |
| `roles` | agency's roles | the role's name | every role, with its description |
| `models` | agency's agents and registry, as the caller | the model as an item's `model` label names it | every model the caller's reachable agents run, narrowed to those of `role` where it is given, and every registered model the caller reaches, each with its provider |
| `repositories` | agency's repositories, as the caller | the repository's name | the repositories the caller reaches |
| `agents` | agency's role agents, as the caller | the agent's key | the switched-on agents the caller reaches, narrowed to `role` where it is given, each read by its label, its key where it has none, with its role and model |
| `rooms` | the receiver's rooms the caller may link | the room's id | the rooms the caller governs that may be linked to a project's room, each by its title, its id where it has none |

A kind this unit does not know is 404 `not-found`; a unit that does not answer is 502 `unreachable`, and the screen
says so, with no entry typed by hand.

## Pipelines

A project's own pipelines stand in bmo-pipeline under the label `project:{projectId}`. These routes judge the
project's permission, `read` to read and `edit` to change, and hand the call on; the answers are bmo-pipeline's. Its
refusal of the thing asked keeps its code and sentence, and any other failure is `unreachable`. Where bmo-pipeline is
not installed the answer is `not-installed`.

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/pipelines` | `{default, pipelines, shared}` |
| PATCH | `/projects/{projectId}/pipelines` | `default`: a name, or null for the shared default |
| POST | `/projects/{projectId}/pipelines` | Makes one: `name`, `node`, `edge` — 201 |
| GET | `/projects/{projectId}/pipelines/{name}?version=` | The project's own, else the shared one, saying which in `shared` |
| PUT | `/projects/{projectId}/pipelines/{name}` | The next version of the project's own: `node`, `edge` |
| DELETE | `/projects/{projectId}/pipelines/{name}` | Removes the project's own — 204 |
| GET | `/projects/{projectId}/pipeline-choices` | `{roles, agents}`, each of `name` and `label`: agency's roles and the project's workers; `read` |

A deleted project's pipelines are removed after its queue is emptied; archiving and handing a project over leave
them.

A node's `seat` in a pipeline written here is a worker of the project: its key, the key of the seat it was copied
from, or its label, case aside.

## Owner records

Each project is stated to bmo-web as the owner record `project:{projectId}` (bmo-app-sdk's `docs/attach.md`,
「Owner records」): its name, room, whether it is archived, and everyone holding a permission on it with that
permission. It is stated as the project is made, renamed, archived, restored or handed over, as its room is made, as
its members or units change, at each members' period and, for every project, as the service starts; a deleted
project's record is marked deleted. A service that keeps something for a project follows these records, and this
unit neither knows of it nor calls it.

## Notices

What waits on the project's people, read from bmo-job as it stands; nothing of it is kept here.

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/notices` | `{questions, checks}`; `read`. `questions` are those put to a person and still open or paused whose item stands in the project's queue, oldest first, each `id`, `itemId`, `title` (its item's), `text`, `choices`, `recommendation`, `state` and `dueAt`; `checks` are the project's items carrying the label `owner-check`, newest first, each `itemId`, `title` and `check` |
| POST | `/projects/{projectId}/notices/checks` | Marks checks done: `items`, 1 to 200 item ids — 200 `{cleared}`, how many were; `edit`. Each item named that stands in the project's queue and carries `owner-check` has that label taken off and its other labels left; any other id is passed over |

Ids are answered as text.

## The TODO queue

The project's TODO items are bmo-job's items in the queue `project-<projectId>`, each carrying the scope
`project:<projectId>`. bmo-job judges no person's reach, so the project's permissions hold over its queue only
where this unit stands in front of it: the screen and the tools read and write the project's TODO items on the
routes below, and this unit calls bmo-job under its own key, else its own caller token. Nothing of an item is kept here but the
id of one whose approval is still to be given, as the beat's step (「The beat」), and the ids of those whose room has
been told they stand unsorted (「Items standing unsorted」).

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/todos?state=&goal=&after=&limit=` | The project's TODO items in queue order, as bmo-job answers them — `{items, more}`; `read`. A `goal` of `none` answers the items that name no goal of this project, which this unit picks out of the queue as it reads it; any other `goal` is bmo-job's own label filter |
| POST | `/projects/{projectId}/todos` | Raises one, judged on the account alone (「Who calls」): `title`, `goalText`, `background?`, `role`, `model?`, `repository?`, `repositories?`, `goal?`, `tags?` (ids of the project's tags, else 422 `unknown-tag`), `pipeline?`, `priority?` — 201 the item as bmo-job answers it; `edit` |
| PATCH | `/projects/{projectId}/todos/{itemId}` | Changes `title`, `goalText`, `background` (a rewrite in bmo-job, refused 409 once the item has ended), `priority`, `position`, `goal` (with `asked?`) or `pipeline` (null takes it off), or `tags` (the whole list, written as the item's `tags` label; an empty list takes the label off), or holds it (`held` true, with a `reason`) or releases it (`held` false) — 200; `edit` |
| PATCH | `/projects/{projectId}/todos` | Moves several at once: `items` (1 to 200 ids), `goal` (null takes them off), `asked?` — 200 `{changed, refused}`, each refused one `itemId`, `code`, `error` and where it has them `whoMay` and `next`; `edit` |
| GET | `/projects/{projectId}/unsorted` | The items standing unsorted (「Items standing unsorted」), each `itemId`, `title`, `state` and `repository` — `{items, more}`, `more` false; `read` |
| POST | `/projects/{projectId}/todos/{itemId}/close` | Closes it as dropped, with a `reason`, which is left on the item as a note — 200; `edit` |

No answer about an item hands on its `asked-in` label, the room an item placed from elsewhere was asked in, its
`told-in` label, the room its news goes to in place of the project's, or its `asked-messages` or `asked-from`
label, which begins with the room it was asked in: a member of the project may not know that room.

An item another queue holds, or one of another project, is 404 `not-found` here. Raising writes the item into
bmo-job with the project's queue and scope and:

- `requesterName` — a supervisor of one room where it files the item itself, else the supervisor of the member who raised it, found among agency's supervisors by its owner
  account, so that supervisor is the item's orderer: agency tells it when the item can be taken and when its
  job ends, and it launches the job, as for any item it ordered. An item raised by an agent's tool takes the
  agent's own supervisor. The same name is the `ordered-by` label, which the item's job takes its orderer, and so its
  account, from;
- the `role` label, and beside it the `agent` label, the member's worker of `role` in the project, where they
  declared one, a copy never; else the `model` label where the call names a `model`. An item carrying neither an
  agent nor a model takes a free project seat of its stage's role at its launch;
- the `account` label — the member's account, so their console reads the item as theirs, as it reads the items
  their supervisors file;
- `repository` — one of the project's repositories, written as the item's `assigneeName`, the field a launch reads
  for where the item is worked, and the `repositories` label — the project's repositories a change reaching
  several of them is lent. Where the item names a goal that concerns repositories of its own, every repository it
  names is one of that goal's;
- for a tool's call that names its round, who asked, as the receiver keeps the messages:
  - where the call names a message, the `asked-messages` label, `<room>:<number>`, whose room the platform takes
    for the one that asked, and the `asked-by` label, `<name> (<chat service>)`, its sender;
  - where it names none, the `asked-from` label, `<room>:<number>,…`, every message of the round, which nothing
    reads as an asking room, and `asked-by` only where one sender's words are all of them.
  A number the room does not hold is passed over, and with none read no label is written. A name is a stranger's
  text, kept to one line of 64 characters at most: a record of who asked, proof of nobody;
- the `goal` label — the goal the item belongs to, where given (「Where an item stands」);
- the `pipeline` label, where the call names a `pipeline`: one the project runs, its own or a shared one, else 422
  `unknown-pipeline`; an item naming none runs the project's default;
- its `goal`, the caller's `goalText`, and its `background`: the caller's `background` where one is written, then the
  project's brief, that brief holding the item's own goal ahead of the project's other goals (「The turn's brief」).

An item a member raises from the screen, on the console credential, opens at once: a member who may `edit` the
project puts work into its queue on their own word, so this unit gives the item its approval right after raising
it, as a change carrying `approval`. bmo-job records it as an approval, not a recommendation, only where its
deployment marks this unit's caller an approver (its settings' `[callers.project] approves`); a deployment that
does not leaves the item a draft until the member's supervisor approves it. An item an agent's tool raises is
given no approval here and stays a draft for its supervisor to approve, as any item an agent raises does. Where
the item is raised but the approval is refused or does not arrive, the raise answers 201 with the item a draft, as
bmo-job holds it, and the beat gives the approval again from the item's id it keeps for that step alone. The item's orderer is notified once it opens, as
for any item.

A `repository` or a `repositories` entry that is not one of the project's is 422 `not-in-project`. What may stand
under a goal is bmo-job's to judge (its `docs/api.md`, 「Goals」), and its refusals `unknown-goal`, `not-in-goal`,
`goal-done` and `placed-by-person` are answered under the same codes with its sentence, `next` naming this unit's
tools where one helps. Moving an item changes its `goal` and `goal-by` labels and nothing else of it: its place in the
queue, its state and its history stand as they were.

### Where an item stands

A call on the console credential is a person's; every other is an agent's. The `goal` label holds a goal's id or
`none`, which says no goal fits and reads as no goal everywhere, `미분류` included. The `goal-by` label, `person`,
says a person decided the place.

- A person may raise with no `goal`. An agent names a goal or `none`, else 422 `goal-needed`.
- A goal a person chose as they raised the item, or a move a person made, sets `goal-by`. A person taking an item
  off every goal takes the `goal` label off; an agent doing it writes `none`.
- A move goes to bmo-job's `/goal-moves`, saying a person decided it where the call is a person's or `asked` is
  true; an agent's other move of an item a person placed is 409 `placed-by-person`.
- A move to where the item already stands writes nothing.

### Items standing unsorted

Which items are unsorted, and which goal a follow-up takes from the item it was raised from, are bmo-job's to
judge (its `docs/api.md`, 「Goals」). Every `[beat] sorting_seconds` the service reads each live project's unsorted
items from it, once the project's goals are all there:

- where any of them is one the room has not been told of, one quiet instruction goes to the room
  (`publisher` `project`, `kind` `project-unsorted`, `agentOnly`, `cause` `housekeeping`) with the number of
  unsorted items, the numbers and titles of up to 20 new ones, and how to list and move them.

The store keeps the numbers of the items told of, and lets one go once it is sorted; a notice the receiver does not
take is not recorded, so the next pass sends it again.

## The room-queue hook

Agency asks its `room-queue` hook point (agency `docs/api.md`, 「Hook points」) as an item is filed in a turn,
and this unit answers it, so an item stands in the TODO queue of the project of the room it was asked in, or of
the project chosen or holding its repositories, whichever tool raised it. As the service starts it registers its route there, `PUT /hooks/room-queue` with `url` (its own
address with the route's path) and `token` (the service token), asking again with a growing wait until agency
takes it; with no agency or no service token set it registers nothing.

| Method | Path | Does |
|---|---|---|
| POST | `/hooks/room-queue` | Answers one ask — `{point, ask}`, `ask` being `room` (the room the item was asked in, or null), `turnRoom` (the room of the turn that files, or null), `account` (or null), `repository` (or null), `repositories`, `byRepository`, `project` (an id, `none` or null), `boundRoom` (or null) and `messages` (the numbers of the messages the filing answers, none where left out) — 200 `{answer}`; agency's key (「Who calls」) or the service token, with no `Holder-Name` |

The answer is null, `{queueName, scope, placed?, toldWhereAsked?}`, or `{code, error, next}`, which agency refuses the
filing with. `placed` and `toldWhereAsked` are given with a place for a filing not asked in a project's room.
`placed` is the sentence telling the filer where the item went and where its later news comes; it has the filer
tell the turn's room only where `room` is that room, or no `turnRoom` is named.

`toldWhereAsked` is true where the item's news goes to the room asked in: the project's room is not made yet, or the
speaker of one of `messages` holds nothing on the project or cannot be named. A filing that names no message is its
account's own, and it is false where the room is made. It is false where `room` is null.

**In a project's room or one linked to it** (「Linked rooms」) the item is that project's: the place where the
account holds `edit` on it and every repository named is one of the project's; else `forbidden` or
`not-in-project`. A `project` naming `none` or another project is `room-of-project`.

**In any other room, or with `room` null,** the answer is null without `byRepository`, or with `project` `none`. A `project` id is judged:
`not-found` where no live project of that id is read, `forbidden` short of `edit`, `not-in-project` for a repository
it lacks. With no `project`, only the live projects that hold one of the named repositories and that the account
holds `edit` on count, a `boundRoom` supervisor reaching that room's project alone:

| Counted | Answer |
|---|---|
| None, or no repository named | null |
| One, holding every repository named | its place and `placed` |
| One, lacking some | `not-in-project`, naming those it lacks |
| Several | `project-ambiguous`, naming each with its id and what it lacks |

A filing is judged on its account alone, whoever else speaks in the room it was asked in or the turn's room.

Where a permission, the room's link or who said a message cannot be read the call itself fails, and agency files
nothing.

## The turn's brief

| Method | Path | Does |
|---|---|---|
| GET | `/projects/{projectId}/brief?account=&goal=` | What an agent working on the project is handed, in the order it is handed: `context`, `goal` (the goal of the item it works, where `goal` names one), `goals` (the ones not done, `active` before `planned`, that goal left out where it is one of them), each as its route answers it, and `text`, all of them laid out as one block of plain text |

A `goal` names the goal of the item the agent works: its own block stands ahead of the project's other goals,
whatever its state, and holds its title, state, why, due moment, repositories and id; one the project does not hold
is answered 422 `unknown-goal`, since a brief that quietly left the item's own goal out would tell an agent its work
serves nothing. The `goal` and `goals` of a brief carry no `todos` or `progress`: a brief never lays the queue out,
and the goals route reads it. `GET /projects/{projectId}/open` takes the same `goal`, so a worker that reads the
project again mid-work is handed its own goal first again.

It reaches an agent by these roads:

- **A job** holds it in its item's background: raising a TODO item, or changing its `background`, lays the project's
  brief, as it stands then, behind the writer's words. The investigating stage is handed the background; any other
  stage reads the brief as it stands now with the `project_open` tool.
- **The project's room** is handed its text through the receiver whenever it changes (「What stands up with a
  project」).
- **A turn in the project's room** opens it with the `project_open` tool, told to by the standing line this unit
  keeps in every agent's brain as its holder (its manifest's holder line, which the gate hands every turn): in a
  room the `project_list` tool answers as a project's, open that project before answering. A holder's rows reach
  every turn of the agents whose brains hold them, whatever room the turn is in, so no project's context or goals
  are left there. Each account's routing rules stand there beside the line (`docs/design.md`, 「Routing
  rules」).
- **A turn elsewhere that carries on a project** reads it with the `project_open` tool.

The text is bounded by `[project] max_brief_chars`.

## The source contract

A source is an attached service that offers links (bmo-app-sdk's `docs/attach.md`, 「The attachment」 and 「Reading
what is linked」). The list is read from bmo-web as a request needs it, so this unit names no source in code or
settings. Its three reads stand under `/links` of the address it stated, each for one reader, the account named in
`Owner-Key`, and this unit calls them under its own key alone, following no redirect. This unit sets `Owner-Key` to
the account the call it carries acts for, and asks only within such a call.

| Method | Path under `/links` | Does |
|---|---|---|
| GET | `/find?kind=&q=&limit=` | The reader's things of `kind` matching `q`, best first — `items`: each `ref`, `title`, `summary?` |
| POST | `/resolve` | For `refs`, each `ref` with `state`: `ok` with `title`, `icon?`, `summary?`, `changedAt`, `path` (the console path that opens it) and `sharePath?` (the console path where the reader shares it, answered to its owner alone where the source shares it); `gone`; or `refused` |
| GET | `/read?ref=` | The thing as plain text: `text`, `truncated`; or 422 `no-text` for a thing with none |

A source answers `refused` for a thing the reader may not open, never its title or anything else of it. A thing
in no state the source can name is `gone`. `read` answers at most what the source itself bounds.

A source that is not attached is absent and is not called: its items stand `absent`, and stay linked, so they
resolve again once it is attached. A source's refusal of a read, of 4xx, is carried as this unit's own refusal of
the same standing, with the source's sentence, and never as 502 `unreachable`: only a source that does not answer or
fails is `unreachable`. The one standing that moves is an item's text, where a source answering 403 or 404 is
answered 403, because the reader's standing is the one thing either way: the source does not open the thing to them.
Where a source refuses a whole read, every item of that source an answer carries stands `refused`.

## Tools

The tools an agent calls stand in `tools/project/`, each declared by its manifest and served by the tool host. The
tool reads the service's address and token from the data root's `env/project.env`, which the service's `tool-env`
verb writes at each deployment, and calls the routes above with the session's holder in `Holder-Name`, so each
call acts for the account agency files that holder under. It calls under the tool host's key
(`env/identity/agency.token`) first, and under the token where there is no key or the service refuses it.

Each call names the round it is made in (「Who calls」): the room as the `run.json` of the session's place records
it, none for a person's typed line or a session with no place, and the message as the `message` argument every
entry takes, or, where it names none, the numbers of the messages the send holds, those pushed into it included. A record that stands and does not read refuses the call.

The tool is one executable answering eleven entries in the `bmo` namespace, each one call of a route above:

| Entry | Does | Route |
|---|---|---|
| `project_list` | The projects the account reads, or with `room` the one whose room it is | `GET /projects` |
| `project_open` | One project's brief, its sections and its items resolved as the account | `GET /projects/{projectId}/open` |
| `project_read` | One item's thing as plain text, as its source reads it for the account | `GET /projects/{projectId}/items/{itemId}/text` |
| `project_link` | Links a thing: `project`, `source`, `kind`, `ref`, `why`, `section?`; with `item`, moves it or writes its line, and with `unlink` true unlinks it | `POST /projects/{projectId}/items`, `PATCH` or `DELETE /projects/{projectId}/items/{itemId}` |
| `project_todo` | Raises a TODO item; with `item`, changes one: its `title`, `goalText` or `background`, or its place under another goal (`goal`) or none (`ungoal`), or its `tags`; with `items`, moves several at once; with `unsorted` true, lists those standing unsorted. With no `project`, lists and moves the account's own global queue items | `POST` or `PATCH /projects/{projectId}/todos`, `PATCH` on one, `GET /projects/{projectId}/unsorted`; `PATCH /todos`, `GET /unsorted` |
| `project_repository` | Lists the project's repositories; with `repository`, includes one agency holds | `GET /projects/{projectId}/repositories`, `PUT` on one |
| `project_goal` | Lists the project's goals with their state, repositories and progress; sets one; with `goal`, changes it or, with `delete` true, takes it out, leaving its items under `미분류`. With no `project`, the same on the account's own list | `GET` or `POST /projects/{projectId}/goals`, `PATCH` or `DELETE` on one; `/goals` likewise |
| `project_tag` | Lists the project's tags; with no `project`, those of the account's own list | `GET /projects/{projectId}/tags`; `/tags` likewise |
| `project_context` | Reads the context; with `text` and `version`, writes it | `GET` or `PUT /projects/{projectId}/context` |
| `project_pipeline` | Lists the pipelines the project's TODO items can name, with its default | `GET /projects/{projectId}/pipelines` |
| `project_room` | Lists the rooms linked to the project's room; with `room`, links it, and with `unlink` true unlinks it | `GET /projects/{projectId}/linked-rooms`, `PUT` or `DELETE` on one |

A filing by `project_link` or `project_todo` is told in the room the agent is answering in by the agent itself, in one
line naming the project, as `docs/design.md` 「Agents and projects」 asks.

## Events

The service publishes each change on its stream, `GET /events`, as server-sent events, each `type` with
`projectId` and the changed object's id; a reader is sent only the events of projects it reads, and the console's
key naming no one is sent every event (「Who calls」).

| Type | When |
|---|---|
| `project.changed` | Made, renamed, archived, restored, handed over, its standing changed |
| `project.deleted` | Deleted |
| `project.members` | A member or a unit added, changed or taken out |
| `project.context` | The context written |
| `project.goals` | A goal set, changed or deleted |
| `project.tags` | A tag made, changed or deleted; a job's tags set |
| `project.item` | An item linked, changed or unlinked; a section changed |
| `project.workers` | A worker declared, copied or taken off |
| `project.repositories` | A repository included or left out |
| `project.pipelines` | A pipeline of the project's made, changed or removed, or its default chosen |
| `project.talked` | A message said, changed or cleared in the project's own room, and every project with a room once the receiver's stream opens again; no words are carried |

## Calls it makes

| Unit | Call | For |
|---|---|---|
| bmo-web | `GET /users/{user}/unit`, `GET /users/{user}/person`, `GET /units/{unit}` | A person's company and home unit with its path, and their posts; a unit's path, company, heads, members, post holders and children, walked down for everyone a joined unit reaches |
| receiver | `POST /rooms` (no `provider`, with `title`, `supervisors`, `openedBy`, and `listed` false) | The project's room |
| receiver | `PUT /rooms/{roomId}/listed` (with `listed` false) | Keeping the project's room off the console's room list |
| receiver | `PUT /rooms/{roomId}/holder` (with `holder` `project`), `DELETE /rooms/{roomId}?holder=project` | Holding the project's room, and removing it with the project |
| receiver | `POST /rooms/{roomId}/accounts`, `DELETE /rooms/{roomId}/accounts/{account}`, `PUT /rooms/{roomId}/title`, `PUT /rooms/{roomId}/archive`, each with `by`, the archive's in its query | Keeping the room's members, title and archive with the project's |
| receiver | `GET /rooms/{roomId}`, `POST /rooms/{roomId}/supervisors`, `DELETE /rooms/{roomId}/supervisors/{supervisorName}` | Reading the supervisors standing in the room, bringing one in and taking one out |
| receiver | `PUT /rooms/{roomId}/own-program` (with `ownProgram` true), `PUT /rooms/{roomId}/brief` (with `brief`) | The room's program of its own, and the project's goal guide handed to it as its brief |
| receiver | `GET /last-messages?rooms=&account=`, at most 200 rooms a call | The newest message of each project's room (「Projects」) |
| receiver | `GET /events` | Following which room was talked in, for `project.talked`; opened again after 1 second, doubling to 60 |
| receiver | `PUT /avatars/room/{roomId}` (a form's `picture`), `DELETE /avatars/room/{roomId}`, naming no account | The project's picture as its room's, or none |
| receiver | `POST /instructions` | Telling a project's room of the items standing unsorted |
| receiver | `GET /rooms/{roomId}/messages/{messageId}` | Who sent a message that asked for a TODO item (「The TODO queue」) |
| receiver | `GET /answerers?room=`, `PUT /rooms/{roomId}/program-room` (with `by`), `DELETE /rooms/{roomId}/program-room?programRoom=`, `GET /rooms/{roomId}/program-rooms`, `GET /rooms/{roomId}/program-room`, `GET /program-rooms?by=`, `GET /rooms/{roomId}/speaking`, `GET /acting-account` | Linking a room to a project's room, unlinking and listing, finding a project by a linked room, the rooms to choose from, whose words a tool's round holds, and who said a message a filing answers |
| agency | `GET /role-agents`, `POST /role-agents` (with `Owner-Key`), `PATCH /role-agents/{agentName}`, `DELETE /role-agents/{agentName}`, `POST /role-agents/{agentName}/copies` (with `Owner-Key`) | Making a member's worker, declared or copied, checking a declared one, switching it off and on, removing it |
| agency | `GET /supervisors`, `GET /supervisors/{supervisorName}` | A member's supervisor, by its owner account; every supervisor, for the room's list and its choices; a supervisor's owner; the account a tool's holder acts for |
| agency | `GET /repositories/{repositoryName}` | Whether a repository is held |
| agency | `GET /jobs?running=true&limit=500`, `GET /jobs?limit=500` | The jobs of the project's items, the two answers merged by id |
| agency | `PATCH /jobs/{jobId}` (`state` `stopped`, `report`) | Stopping a deleted project's running jobs |
| agency | `PUT /hooks/room-queue` | Registering this unit's answer for where an item filed from a room goes (「The room-queue hook」) |
| bmo-job | `POST /items`, `GET /items`, `PATCH /items/{itemId}`, `POST /items/{itemId}/rewrites`, `POST /items/{itemId}/notes` | Raising, approving, reading and changing the project's TODO items, as the caller `project` its settings name an approver; reading the items carrying a check |
| bmo-job | `PATCH /items` (`ids`, `labels`) | Taking a check off, the relabelling that merges: an item's own change replaces its labels whole |
| bmo-job | `GET /goals?scope=`, `POST /goals`, `PATCH /goals/{goalId}`, `DELETE /goals/{goalId}` | The project's goals (「Goals」), removed with a deleted project |
| bmo-job | `GET /goals?account=`, `POST /goals`, `PATCH /goals/{goalId}`, `DELETE /goals/{goalId}`, `POST /goal-moves`, `GET /unsorted-items?account=`, each with `Acting-Account` | The account's own goals in the global queue (「Goals of the global queue」) |
| bmo-job | `GET /tags?account=`, with `Acting-Account` | The account's own tags |
| bmo-job | `PUT /goals/{goalId}`, `GET /goals/{goalId}` | Carrying a goal this unit's store held, and reading it back |
| bmo-job | `POST /goal-moves`, `GET /unsorted-items?scope=` | Moving the project's items between goals, and reading the unsorted ones |
| bmo-job | `GET /questions?addressee=person&state=open,paused` | The questions waiting on a person, for the notices |
| bmo-job | `PATCH /queues/{queueName}` | Pausing the queue at archiving and at a delete, opening it at a restore |
| bmo-job | `PUT /scopes/{scope}/room` (`roomId`) | Binding the project's scope to its room, so what concerns its items is told there |
| brain | `POST /declarations` (`heldBy` `project-account-<account>`, `within` that account, `memories`), `DELETE /holders/{holderKey}` | An account's routing rules declared whole, and withdrawn where no project is left to name (`docs/design.md`, 「Routing rules」) |
| bmo-pipeline | `GET`, `PATCH`, `POST /owned-pipelines/{owner}`; `GET`, `PUT`, `DELETE /owned-pipelines/{owner}/{name}`; `DELETE /owned-pipelines/{owner}` | The project's own pipelines (「Pipelines」), and their removal with a deleted project |
| agency | `GET /own-room-settings/{roomId}`, `GET`, `PATCH`, `DELETE /own-room-settings/{roomId}/{supervisorName}`, `GET …/{supervisorName}/models` (a manager's with `Owner-Key`), `DELETE /own-room-settings/{roomId}` | What a project's room lays over its supervisors' settings, and its removal |
| agency | `GET /supervisors?bound=all` | The room's list and the names taken in it, supervisors of one room among them |
| agency | `GET /room-supervisors/choices`, `POST /room-supervisors`, `GET`, `PATCH /room-supervisors/{supervisorName}` (with `Owner-Key`), `PUT /room-supervisors/{supervisorName}/rest` | A project's own supervisors, made, changed and rested |
| receiver | `PUT /rooms/{roomId}/supervisors/{supervisorName}/answering`, `DELETE /supervisors/{supervisorName}?forgetBrain=true&force=true` | Turning a project's own supervisor off and on in its room, and removing it with its memory |
| agency | `GET /roles` | The roles a pipeline's node may name |
| sources | `/links/find`, `/links/resolve`, `/links/read` | The source contract, for the screen and the tools |
| bmo-web | `GET /attachments`, `PUT /owners/{label}`, `DELETE /owners/{label}` | The attached sources, and each project's owner record (「Owner records」) |
| bmo-web | `POST /callers/check`, `PUT /relations/designed` | What the unit behind a caller's key holds (「Who calls」), and this unit's own design, declared at start |

The unit's own key (`<data root>/env/identity/project.token`) goes first on every call above: as the bearer to the
receiver, agency, bmo-job and bmo-pipeline, and as `Caller-Key` beside the token to bmo-web. A unit that answers 401
or 403 is asked the same once more under the token alone, said once in the journal for each address; the
declaration, the attachments, the owner records and the sources are not asked again without the key. The brain is asked under its token alone: a key declares there its own
unit's holder only, and each routing-rule holder is an account's.

## The beat

Every `[beat] seconds` the service finishes what a request left pending: a room not yet made, a scope not yet bound
to its room, an owner record bmo-web did not take, a deleted project's pipelines not yet removed, members not yet
carried to the room, a member's seat not yet copied, a worker whose removal waited on its run, a queue to pause or release, an approval a
 screen-raised TODO item did not get, an entry a schema step left to be raised, a project's goals not yet carried to bmo-job, a room still to be kept off the console's room list or held, a room still to be handed its project's picture, what a deleted
project left to end, a room's settings not yet removed, a project's own
supervisor still to be seated, rested, woken or removed, an account's routing rules the brain did not take. As the service starts it leaves every
project's owner record to be stated, and every project's room, archived ones among them, to be kept off that list,
held once more and handed its brief. Every `[beat] members_seconds` it reads each joined unit's members anew
from bmo-web, since a person joins or leaves a unit there with no call here: the room's members follow, and a
person no longer reached loses their workers as a member leaving does. Before that it takes every account deleted
since out of every project, archived ones among them, and passes on those it owned (`docs/design.md`,
「Who owns a project」). On the same period it states every live project's owner record, writes its routing rules
anew, removes the copies agency no longer holds, and copies each member's global seats that have no copy there. Every `[beat] sorting_seconds` each live project's queue is sorted (「Items standing
unsorted」). Each step is idempotent, so a beat that meets a step already done changes nothing.

| Method | Path | Does |
|---|---|---|
| POST | `/beats` | Runs one beat now, taking every waiting step whatever its next try says, reading the members anew and sorting the queues — 204; the service token alone, with no account |

## Settings

The defaults stand in the repository's `settings.toml`; a deployment overrides them with `env/project.toml` under
the data root, which its release links beside them as `settings.local.toml`, and `BMO_PROJECT_<TABLE>__<KEY>` in
the environment overrides both. A unit this one calls is named by its address and the file holding the token it
calls with, a relative token file read under the data root's `env/` folder; an empty address reads the unit's own
settings files under the data root instead, as its other callers find it — bmo-web's `env/web.toml`, the
receiver's `env/receiver.toml` and `env/receiver.token`, agency's `env/agency.env`, the brain's `env/brain.env`,
bmo-job's `env/bmo-job.toml`,
bmo-pipeline's `env/pipeline.env` (its port; the token is agency's, from `env/agency.env`) —
and where this unit's key is refused bmo-job is called with this unit's own caller token, `env/job-project.token`, which the install
generates and bmo-job's settings name as the caller `project`. A unit whose files stand nowhere is not named, and a call to it is `unreachable`; a file
that stands and cannot be read, holds no address or token, or a named unit whose token file is missing or empty, stops
the service at start, naming the file and the key. Where neither `[server] data_root` nor `HOME` names a data root, or
neither the settings folder variable nor the binary's own folder names the settings folder, the service does not start.

| Key | Holds |
|---|---|
| `[server] listen` | Where the service answers, as host and port |
| `[server] token` | The service token; an empty one lets no caller in by it |
| `[server] data_root` | The data root, under which the units' keys stand (`env/identity/`); the deployment's conventional one under the home where empty |
| `[console] token` | The console credential; an empty one reaches nothing |
| `[console] folder` | The console bundle's built folder |
| `[store] path` | The SQLite file; a relative one is read under the data root's `project/` folder |
| `[web] address`, `[web] token_file` | bmo-web |
| `[receiver] address`, `[receiver] token_file` | The receiver |
| `[agency] address`, `[agency] token_file` | Agency |
| `[brain] address`, `[brain] token_file` | The brain |
| `[pipeline] address`, `[pipeline] token_file` | bmo-pipeline; with no address and no file of its own it is not installed |
| `[job] address`, `[job] token_file` | bmo-job, with the token of this unit's own caller there, which bmo-job's settings name `project` |
| `[project] max_context_chars` | The context's limit, by default 8,000 |
| `[project] max_brief_chars` | The brief's limit, by default 16,000 |
| `[beat] seconds` | How often the beat runs, by default 30 |
| `[beat] sorting_seconds` | How often the queues are read for unsorted items, by default 300 |
| `[beat] members_seconds` | How often the joined units' members are read anew, by default 300 |
