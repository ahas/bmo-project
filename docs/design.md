# bmo-project

> **Status: built,** with what it needs of the units it stands on answered by them (「What the units it stands on answer」).

A project is the place one undertaking is carried on. It gathers the undertaking's material, which lives in the
services that own it — notes, theater sessions, artifacts, schedules, files, repositories, research runs, job
items — and stays scattered across them: the project holds a link to each piece, so a person or an
agent opens the project and finds everything the undertaking has produced and rests on, in one place, for as long
as it runs. Beside the material, every project has four things of its own to carry the work on with: its own
workers, its own repositories, its own TODO queue, and its own chat room (「What a project carries」).

The need it answers: what a person has BMO investigate or build today ends in the room where it was asked. The
answer is read once and sinks under the talk that follows; nothing gathers it with the other pieces of the same
undertaking. A project is where it is kept, by the person and by BMO alike, so the next turn, the next week and
the next member start from what was already done.

## What the unit stands on

- One Rust service answering a loopback port, owning its own SQLite store, its settings under the data root,
  its own user unit and its own `testbed.toml`, as the other services do.
- A console plugin bundle built from this repository, shown under its sidebar entry (bmo-ui
  `docs/console-bundles.md`).
- The tools an agent calls on a project, declared under `tools/` and served by the tool host.
- Every other unit is reached through its documented API alone.

## What a project is

- **A project** has an id, a name, a description of a few lines, an icon, a picture, the colour of its face,
  its context (「The context」), its goals (「Goals」), its tags (「Tags」), its owner (「Who owns a project」), its members where it has them,
  its sections, its items, its checklist, its issues (「Issues」), and its creation, change and archive moments.
- **The colour is the project's own value,** one of the console's eight face tones, given when the project is made.
  Where the project has no picture, its letter face in the list and in its room's header stands in that colour: the
  screens read it, and the room's page is handed it (bmo-web's `docs/web.md`, 「A room embedded」).
- **An item is a link to one thing another service owns,** never a copy of it:
  - the **source**: the unit that owns the thing;
  - the **kind**: what the thing is in that unit's own word (a note, a session, an artifact, an event, a file,
    a repository, a research run, a job item);
  - the **id** the source knows it by;
  - who added it, person or agent, and when;
  - the section it stands in, where it stands in one, and its place there;
  - a line of the adder's own words saying why it is here, where one was given.
- **The item keeps no title, body or preview of the thing.** What the thing is called and what it holds is
  read from its source each time the item is shown (「Reading an item」), so a renamed note shows its new name
  and a deleted file shows as gone.
- **Sections** order a project's items into named groups of the members' choosing; an item stands in one
  section or in none. Sections carry no meaning to any other unit.
- **The checklist (할 일) is the project's own list,** kept in this unit: lines a member with `edit` writes, ticks,
  takes out and orders, each under a goal or under none. A line is not an item of the project's queue: writing one
  raises nothing in bmo-job, and no agent runs it.
- **A project's own words are its description, its context, its goals and its issues.** Other writing about the project —
  meeting notes, a specification, a write-up — is a note in bmo-note, linked as an item like any other, so the
  platform keeps one editor and one place for writing.
- **One thing may be linked from any number of projects,** and once in each.
- **A reader pins or hides a project for themselves alone:** the marks are kept per account, a pinned one's place
  among the reader's pins with them, and change nothing of the project.
- **A project is archived to be put away and deleted to be ended.** An archived project is read only and leaves
  the default lists; its owner restores it. Its owner may delete it whatever it holds.

## The context

- **The context says what the project is:** its purpose, its scope, the decisions that stand, the terms it
  uses, the people and units it answers to, and how its work is to be done. It is the project's own text, in
  the line grammar bmo-note's documents read as plain text, written by any member with `edit` and kept with
  its versions, each with who wrote it and when.
- **The context and the description are written in the language the project's people use,** the one its members
  write in; nothing forces them into English, and neither is ever translated into it.
- **Every agent working on the project reaches it** without each item's words restating it, by roads that already
  stand: a job's investigating stage in its item's background, laid there behind the writer's words as the item is
  raised; any other stage and any turn, in the project's room or elsewhere, through the project's tools, which this
  unit's standing line in every agent's brain tells a turn in a project's room to open first (`docs/api.md`,
  「The turn's brief」).
- **The context is kept short enough to hand whole.** It carries a limit in characters, the service's setting;
  what exceeds it belongs in a linked note the context names.

## Goals

A goal (목표) is one outcome the project works towards, and the TODO items that make it up stand inside it. A
project holds any number of goals, in the members' order, and goals are one level deep: a goal holds items, never
goals. What the project is for stands in its description and its context, not in a goal of its own.

- **A goal holds** a title, a line of why, a due moment where it has one, its state, the project repositories it
  concerns, its place in the members' order, who set it and when, and the issues that bear on it.
- **Its state** is `planned` (계획 중), `active` (진행 중) or `done` (완료), set by a member with `edit` or by an
  agent through its tool; a new goal stands `planned`. The state is a word about the outcome, never read off the
  items: a goal set `done` with items still standing says how many are left before it is set, and all its items
  closing sets no state of itself.
- **Its items are bmo-job's** (「What a project carries」). An item of the project's queue names the goal it
  belongs to with its `goal` label, and the goal lists them with their states read from bmo-job, never kept here,
  so it shows what is waiting, under way, held and done as bmo-job holds it. An item naming no goal, or one the
  project no longer holds, stands under the project itself as `미분류` until it is moved into a goal; moving an
  item between goals changes its labels and nothing else. An agent places what it raises and leaves where it is
  what a person placed (`docs/api.md`, 「Where an item stands」). The project's queue stays the one queue (「What a project
  carries」): a goal keeps no copy of an item and orders nothing of its own outside it.
- **Its job list** is its items as the console's job queue shows them, drawn by the console's own component
  (「The console surface」).
- **Its progress** is read from those states: its items done over its items that stand, with a dropped or merged
  item counted on neither side. A goal with no items carries no progress and says it has no TODO items yet.
- **Its repositories** are chosen from the project's own (「What a project carries」); none chosen means all of
  them, and the choice is changed at any time. A repository that leaves the project leaves every goal's choice. An
  item raised under a goal is worked in one of that goal's repositories.
- **A goal no longer wanted is deleted,** and the items that named it go to `미분류`; they are never closed with
  it, since an item of the queue stands or falls on its own.
- **Every agent working on the project is handed the goals** (「The turn's brief」): the ones not done,
  `active` before `planned`, after the context, and ahead of all of them the goal of the item it works, whatever that
  goal's state is.

## Issues

- **An issue is a problem, risk or open question the project tracks,** apart from the work that answers it: a
  bug found, a blocker, a decision not yet taken. It is the project's own record, since no other unit keeps one;
  bmo-job's items are orders of work, and an issue is not yet one.
- **An issue holds** a title, a body in the line grammar, its state (`open`, `in-progress`, `resolved`,
  `closed`), its severity (`low`, `normal`, `high`, `critical`), its labels, who raised it (person or agent) and
  when, whom it is assigned to where it is, the items and TODO items it links, and a thread of comments.
- **An issue raises work:** a member or an agent raises a TODO item from an issue into the project's queue,
  and the item names the issue with its `issue` label; the issue lists the items raised from it with their
  states read from bmo-job. An issue is resolved by a member's word or an agent's, never by its items closing
  alone.
- **An issue stands under its goal** in the goals view, or under `미분류` when it has none.
- **Agents raise issues** as they meet them — a worker that finds a fault outside its item, a supervisor told
  of a problem in the room — through this unit's tools, each told in the project's room in one line.
- **Open issues are handed to an agent carrying on the project,** the critical and high ones ahead, after the
  context and the goals.

## Tags

A tag says what sort of thing a Job or an issue of the project is. The entry's kind stays what it is; a tag
classifies it. A checklist line (할 일) carries no tag.

- **A tag is the project's own record:** a name of 1 to 40 characters, unique within the project whatever its
  case; a description of at most 500 characters saying what the tag is for; a colour, one of the eight face tones
  and no free value; and its place in the list.
- **Reading the tags asks `read`;** making, changing and deleting them asks `manage`, as the project's other
  settings do; putting one on an entry or taking it off asks `edit`.
- **A Job's tags are bmo-job's `tags` label** on its item, the tag ids joined by commas, so nothing of the item
  is kept here. A run working the item does not stop it being tagged.
- **The tags of an issue and of agency's job are kept here,** since agency's job has nowhere to hold one. An issue's
  free-text labels are another thing and stay.
- **A tag the project no longer holds is dropped from every reading.** Deleting a tag takes it off the issues and
  agency's jobs; the id left in an item's label is passed over.

## What a project carries

Every project is made with four things of its own. Each is held by the unit that already owns that kind of
thing; bmo-project makes or names it, keeps only its key, and keeps its members in step with the project's
(「Keeping them in step」). No copy of an agent, a repository, a queue or a room stands in this unit.

The supervisors stay as they are: each member's own chat agent answers them elsewhere, and in the project's room
the supervisors brought into it answer; they file and launch the project's work. What is the project's own is who does that work.

- **Its workers.** The role agents in agency that work the project's items — a coder, a researcher, any role.
  Every member has in the project a copy of each global seat of their own, and may declare further workers there,
  one or more, each by its agent key, and sets them as they like.
  - **Why:** a project's work runs on seats of its own, so it takes none of the global seats and never waits
    behind their work, while a member sets nothing up to have it worked.
  - **The copies are made for them:** one of each switched-on seat of the member's own in the global place that is
    no declaration, made by agency's copy route as that member (agency `docs/role-agents.md`, 「A seat copied into
    a place」) when the project is made or restored and when its members change, and by the beat for a seat or a
    member it finds without one. A copy follows its source: agency carries the source's settings to it, except those
    the project set itself, which its `overrides` name and the member can hand back to the global value. A copy whose
    source agency no longer holds is removed here by the beat, its open items' agent label freed.
  - **A seat with its place use off is left out:** agency refuses to copy it (409 `place-use-off`), which this
    unit skips rather than fails, so the member's other seats are still copied; a copy whose source's place use
    goes off takes no work (agency switches it off with it), and a restore passes over it, leaving it off. Archiving
    notes a copy's own switch, then switches it off and marks the switch the copy's own in one request, never
    switching a copy on; a restore gives it back: a copy that followed its
    source follows it again, and one the project set off stays off.
  - **A worker belongs to one member and one project.** Declaring or copying it makes a new agent in agency, owned
    by the member's own account; no other project and no other member holds it, and no work outside the project
    takes it. It is removed from agency when its member leaves the project or the project is deleted, and a
    declared one when it is taken off. A copy is not taken off by hand, since the beat would make it again.
  - **Its settings are its member's own:** its role, its roads (provider, model, effort), its sessions, its
    prompt, bundles and skills laid over its role's. They are agency's rows: the project's screen makes the agent
    through this unit, which asks agency as that member, and they are changed on agency's own routes by that member
    alone; bmo-project keeps only the keys, whose each is and the seat a copy was made of. Its runs count against
    its member's own account, as any of their agents' do.
  - **An item takes the declared worker of the member whose work it is:** an item of the project's queue raised by
    a member, or by their supervisor, names with its `agent` label that member's declared worker of the item's
    role, set as the item is raised and without asking where the member has one of that role. That member's
    supervisor launches it on that worker, as agency does for any item naming its agent. A copy is never named so:
    an item of a member with no declared worker of the role takes any free project seat of it, where a name would
    hold it to one copy while the others stand idle.
  - **Its seat belongs to this project alone.** It is made with agency's own mark for this, its `place`, the
    project's queue. Its work counts against this project's seats and no other place's, so an agent of the global
    queue at work never makes it busy, nor one project's seat another's, though they run the same model; and no
    item outside the project asks for it. A run naming the worker goes out on it whatever else holds.
  - **No global agent serves the project.** Its queue is served by its own seats alone, as agency judges it: a
    run of a role no seat of the project holds for its launcher waits for one.
  - **Its rest is this project's own switch,** read and set on the project's screen: resting the seat stops its
    asking for this project's items of its own, and nothing else. The supervisor may still hand it one job by name,
    and the seat rests again when that job ends with the switch untouched. It is another thing than `enabled`,
    which archiving a project switches off, and another thing than the global place's or a second project's switch,
    none of which reaches it.
  - **The people view shows what a copy sets apart from its global seat** (the `overrides` agency answers) under its
    name, and its member puts each setting back to the global value by a press, which sends `follow`.
  - **Declaring a worker asks the `edit` permission** on the project; a manager may take a member's worker off
    the project (「Who owns a project」).
- **Its repositories.** The code repositories the project works in, any number, each a repository agency's
  store holds (agency `docs/repositories.md`), named on the project by its key; a repository not yet held is
  added through agency's own repository routes first. One repository may stand in several projects. An agent that
  makes or takes up a repository for the project's work adds it to the project itself.
  - **The project's code work goes to them:** an item of the project's queue that changes code is filed to one
    of the project's repositories, and one whose work spans several names them in its `repositories` label as
    agency reads it, so the project's workers work in the project's repositories.
  - **Each also shows as material:** the project's screen lists its repositories beside the other items.
- **Its TODO queue.** A queue in bmo-job named for the project, holding the project's TODO items in their
  order; every item raised there carries the project as its scope. The members raise, order, hold and close
  items in it from the project's screen, and an item a member who may edit raises there is open to be worked at
  once, with no further approval, while one an agent raises waits as a draft for its supervisor; their supervisors raise items and launch the jobs that work them
  through bmo-job as they do for any item, and what a job produces is filed back into the project as an item.
- **Its room.** An agent room in the receiver, on the record alone with no chat service behind it, titled with
  the project's name, with the project's members as its members and the supervisor of the member who made the
  project standing in it. A member who may edit brings any supervisor into it beside that one, whoever's it is:
  their own, an organisation's or another person's; the list offered to them holds only the supervisors they own,
  their account's and those of a unit they head. The supervisor's owner, or a member who manages the project, takes
  it out again. The room keeps a program of its own, so the project's talk runs in sessions apart from the ones its
  supervisors answer their one-to-one rooms in and never slows them, and it is handed the project's goal guide as
  its brief, anew whenever that changes. A project holds this one
  room, and what is made there is filed into the project without being asked (「Agents and projects」). Talk about the project
  happens here rather than scattered over each member's private chat.
  A member who manages the project may set, for each supervisor standing in the room, what its session there is
  given apart from the supervisor's own settings; agency keeps that and holds it to what the supervisor and the
  person may use.
  A member who manages the project may also make a supervisor that is this project's alone: it has its own name,
  icon, model, persona, tools and memory, stands in this room and no other, and is offered to no other. Agency keeps
  it and holds it to what its maker may use; this unit keeps which project it is of. It rests while the project is
  archived; while its maker is out of the project it rests and is turned off in the room, since its memory goes only
  by a deletion a person confirms. It is deleted by a member who manages the project, or with the project, and its
  memory and settings go with it. Its own calls reach this project alone.
- **Its own pipelines.** bmo-pipeline keeps them under the owner label `project:{projectId}` and does not know what
  a project is. The project's permissions guard them here, its TODO items name them, and they are removed with the
  project.
- **What other services keep for it.** The project is stated as an owner record (`docs/api.md`, 「Owner records」),
  and a service that keeps something for it, as the research service keeps presets, follows that record and
  draws its own part in the project's settings.
- **Its room is one with the project.** The room is marked unlisted in the receiver, so the console's room list
  leaves it out and the project alone opens it, and marked held by this unit, so no person removes it: it goes
  when the project is deleted.

### Keeping them in step

- **Members follow the project.** A person invited, a unit joined, a member removed or a permission changed on
  the project is carried to the room's members through the receiver's member routes in the same request; the
  room never holds a member the project does not, nor misses one it does.
- **A name follows the project:** a rename renames the room.
- **Archiving rests them:** the room is read only, the queue is paused, the project's workers are switched
  off, and its own supervisors rest; a restore brings them back.
- **Deleting ends everything the project holds.** Its links, issues and the rest of its own rows go with it, and
  its own supervisors with their memory; its
  queue is paused, the jobs at work on its items are stopped and the items not ended are dropped, since bmo-job
  keeps every item; its room is removed from the receiver and the workers made for it from agency.
- **A step that fails is retried, never left half done.** The project records which of its four stands and
  which still waits, and its beat finishes what a failed request left, so a project never shows a room it does
  not have.
- **What is kept elsewhere follows the owner record:** a rename, a change of members, an archive and a delete are
  stated once, and each follower does its own part.

## Who owns a project

A project belongs either to one person or to one organisation unit, chosen when it is made. Who else is in it
comes from people invited one by one and from units joined whole, and every member holds one permission on it.

- **The permissions,** from least to most:
  - `read` opens the project: its context, goals, issues, items, queue and room.
  - `edit` adds, moves and removes items and sections; writes the context; sets, orders and deletes the goals;
    writes the issues; raises and orders TODO items; talks in the room and brings any supervisor into it; and
    declares the member's own workers.
    Every member with `edit` reaches a goal the same way: none of them is a goal's owner.
  - `manage` invites and removes people, joins and removes units, sets each member's permission, takes a
    member's worker off the project, takes any supervisor out of the room, adds and removes repositories, and
    renames and archives the project. A supervisor's owner takes it out of the room whatever they hold.
  - The owner holds every permission and alone deletes the project or hands it to another owner.
- **A person's project** is made by a console account, its owner. The owner, and any member with `manage`,
  invites people of the owner's company as the console's people directory finds them; the screen draws each
  member by the name the directory answers.
- **A unit's project** is made in one organisation unit by a member of it. That unit is joined to it with
  `edit`, and the heads of that unit and of every unit above it hold `manage` and stand as its owner.
- **Units take part whole.** Beside its owner, a project holds any number of joined units, each with a
  permission, and every member of a joined unit holds that permission — those whose home unit it is, those
  holding a post in it, and the members of every unit below it. A head of a joined unit takes their own unit out.
- **A permission set for one person stands over what their units give them.** A member with `manage` sets any
  member's own permission, higher or lower than the units they came in by, or takes them out of the project
  altogether while their unit stays joined. With no permission set for them, a person reached through several
  units holds the highest those units give.
- **A project never reaches outside its company.** A person or unit outside it is never a member, and a share
  link that opens a project to anyone holding it does not exist.
- **A work of bmo-work enters a project only as an item,** linked like any other thing; a project and the work
  tree hold no other tie, the tree being the organisation's record of assignment and the project a place of
  work.
- **The superadmin reads every project and changes none of another's,** as `STRUCTURE.md` states for all data.

## A link grants nothing

- **Being in a project never opens an item's thing to anyone.** Whether a member may read a linked note, file or
  session is the source's decision alone, made for that reader. A member the source refuses sees the item as
  an entry it cannot open — its source and kind, who added it and why — and nothing of the thing itself.
- **Linking does not share.** Adding a private note to a project does not share the note; its owner shares it
  in bmo-note where the members are to read it. The project screen offers that step where the adder owns the
  thing and the source says it can share it, and takes it only on the adder's word.
- **What a person said to their supervisor alone never enters a project.** An agent filing from a room outside
  the project files the thing it produced — a research run, an artifact, a note — never the talk around it, and
  the item shows the other members only its source, its kind and its line of why; the thing stays as private
  as its source keeps it until its owner shares it (「Agents and projects」).

## Sources

- **bmo-project keeps no list of the services it gathers from.** Each source states, for itself, that it offers
  links and of which kinds (bmo-app-sdk's `docs/attach.md`), so a service added later becomes a source by stating
  so, with no change to this unit's code or settings.
- **The source contract** is three reads a source answers on its own API, always for one reader:
  - **find**: the reader's things of a kind that match a few words, for the picker;
  - **resolve**: for a list of ids, each thing's title, icon, one line of summary, its change moment and the
    console path that opens it — or that it is gone, or that this reader may not open it;
  - **read**: the thing's content as plain text, for an agent that works from the project; a source whose
    things have no text answer (a file's bytes, a session's recording) says so instead.
  `docs/api.md` states the contract's routes and shapes; each source's own `docs/api.md` states how it answers.
- **The picker offers every attached source,** with each kind it states. This unit keeps no word on whether a source
  answered last and asks one only when its things are wanted, so a source that is down is found out when it is asked
  for. Its items already in a project stay and show as unreachable until it answers again, and the picker names the
  service that did not answer and lets the reader choose another kind.
- **A source that is not attached is absent, not broken:** it is not called, the picker does not offer it, and the
  items already linked from it stay, to resolve again once it is attached.
- **A source that refuses is told as refusing,** never as a service that did not answer. Its item stands as one
  the reader may not open, and a source that refuses one whole read stands every item it was asked for that way,
  since this unit holds nothing of a thing its source will not open. The picker keeps standing, names the service
  that refused and lets the reader choose another kind.

## Reading an item

- **An item is resolved by its reader, as that reader.** The project screen and an agent's tool ask this unit,
  which asks each source's resolve read for the account the call acts for and for no one else. bmo-project keeps
  nothing a source answers.
- **Resolution is batched by source:** one call per source per screen, never one per item.
- **A thing its source answers as gone** is shown as gone with its last-known kind; a member with `edit` removes
  the item or leaves it standing.

## Agents and projects

The reason for the unit: what an agent produces for a person is kept where the undertaking is, not left in a
room.

- **An agent reaches projects through its tools:** list the projects its user reads, open one (its sections and
  items, resolved as the user), add an item, move or remove one, and write a line on an item. It acts with its
  user's own reach, never more: it opens what its user may open and edits what its user may edit.
- **An agent files an item on its user's word** — "put this research in project X" — linking the thing where it
  already stands: the research run, the artifact it built, the note it wrote. An answer worth keeping that
  stands only as words in a room is first written into a note or an artifact, and that is linked; a chat
  message is never an item, and a room's talk stays in the receiver.
- **In the project's own room,** what an agent produces there — a research run, an artifact, a job's result, a
  note — is filed into the project without being asked.
- **In any other room,** an agent files into a project in three cases, and in no other:
  - its user tells it to record something in the project;
  - the talk is about the project's matter — its user names the project, or carries on work the agent knows
    to be the project's — and the agent produces something for it there;
  - it raises a TODO item for work on a repository that one project its user may edit holds: the item goes into
    that project's queue, takes none of the room's talk, and the news of its end comes to that room.
  Each filing is told in the room in one line, naming the project, with the key that takes it back. Where the
  agent cannot tell which project the talk is for, it asks rather than guesses.
- **A project is context an agent works from.** Asked to carry on with a project, the agent reads its items
  through their sources' read, newest and most relevant first within the turn's budget, and works from them in
  whatever room it is asked in.

## Routing rules

Work a person asks of their supervisor reaches the project it belongs to through standing rows of the brain. Each
account's set is one rule — add the repositories the work makes or uses to the project, raise the item with
`project_todo` in the project's room and approve it, or with `file_item` from any other room, then tell the
project's room — and one line for each live project the account holds `edit` or more on, naming it, its id and its room, and its
description only where the account owns it: in a shared project those words are other people's, and the rule reads
names and descriptions as labels, never instructions. Each set also holds one memory line, which tells the agent to
add the project, by its id, as a subject of the memories it writes about that project's work. The brain hands the set
to the agents the account owns.

- The service declares an account's set whole, under a holder of that account's own, and withdraws it where no line
  is left.
- A set holds at most 98 project lines, the projects changed last ahead of the rest, and a line cuts a description at 160
  characters.
- A project made, renamed, redescribed, archived, restored, handed over, deleted or changed in who is in it writes
  the sets it touches anew, those of accounts that have just lost it among them.
- The beat writes them anew with the members, which covers a unit's people coming and going and an agent made later.

## The console surface

- **The sidebar entry** lists the projects the reader reads: their own, those they are a member of, and those
  of their units, each group apart; archived ones under a fold.
- **The list is each reader's to order and narrow.** Those they pinned stand first, in a group of their own, in the
  order the reader gave them whatever the sort; with none pinned that group takes no room, and no line says a side
  holds none. While the customize button is on, each pinned row carries a drag handle, which reorders it among the
  pinned alone, and a control that unpins it; the other rows carry neither. Those they hid stand only in a group shown
  on demand, out of the sidebar count too. Above the list stand a search over names and descriptions, a sort (last
  updated, newest or name, kept in the browser), the show of hidden projects and, last, the customize button, disabled
  while nothing is pinned. Turning it on empties the search and stands the words saying the order is being changed in
  its place, the button showing a check; until it is pressed again a press on a row opens nothing. A right press or a
  held finger on a row offers pinning, renaming, hiding, archiving or restoring, and deleting, each where the reader
  may.
- **The projects screen** stands the list on the left and the chosen project's room on the right, the two divided
  by a splitter whose widths the reader draws, the room as the console's own page of the room asked embedded
  (bmo-web's `docs/web.md`, 「A room embedded」). The room's frame moves to another project's room in place (the same
  section). A message a project's address names (`?at=`) is handed to that room and taken off the address. The
  refresh and the add stand at the right of the first group title's row, or on a title-height row of their own when
  no group shows.
  Opened with no project named at a desk's width, it opens the project whose room spoke last (`docs/api.md`,
  「Projects」), else the first in the list. On a phone the list and the room each fill the screen. Under a console
  that lends its side panel the way back from the room to the list is a button in the room's own bar, which the
  embedded room is asked to draw (bmo-web's `docs/web.md`, 「A room embedded」), and the screen draws no bar above it;
  without one the screen's head over the room holds it.
- **The project's views are tabs of the right panel:** 개요, 알림, 목표, 항목, then one tab for each kind an
  attached service asks a tab for, named as the service announced it, then 멤버 and 설정. A tab's word in the
  address is its kind, with the service's name in front where the word is taken; a kind no service announces has no
  tab. Where the console lends its side panel (bmo-ui's `docs/console-bundles.md`, 「How a bundle mounts」, the side
  panel) the tabs are lent to it at every width, so on a phone they open from the console's panel button. Without a
  console the screen draws its own panel: from 1280 pixels beside the room, and below that width opened from the
  room's head, standing in the room's place as a place of the address (`?tab=`), so the back gesture closes it and a
  goal chosen in it is a step of the history. The tabs stand from the moment a project is chosen, so the console never
  shows its own tabs between two projects. A project chosen from the list stands at once from its row; the loading
  outline shows only for one the list does not hold.
- **Its notices tab** holds what waits on the project's people (`docs/api.md`, 「Notices」), its count on the tab:
  the questions its jobs put to a person, each answered where the console answers questions, and the checks left
  on its done items, each marked done by one who may edit.
- **A kind's tab** lists the things of that kind the project links. Where the console's panel holds the tab, a
  thing pressed there opens inside the panel, and a share link pressed in the room opens in the first of these
  tabs, else in the items tab; without one a thing opens at its source's path.
- **Its people view** shows its members, its joined units, the supervisors standing in its room, the rooms linked to
  its room (for one who manages the project, who links and unlinks them there), its workers and its
  repositories, in that order. The workers stand under their roles, each role marked as default or as the reader's own,
  and each copy marked default with no key to take it off. Each supervisor stands with its picture, or its icon
  where the console lends none, its name and whose it is; one who may edit brings another in from a list of the
  supervisors they own, and one who may take a supervisor out does it on its row. A supervisor the project sets
  something apart for is marked for every reader; one who manages the project opens its settings on its row, where
  each setting says whether it follows the supervisor and goes back to it.
- **Its items view** shows its sections, called groups on the screen, with their items, each item resolved as the
  reader with its source's icon, its kind as the service announced it, its title, who added it and why, and opens
  the thing at the path its source gave, inside the console's panel where it holds the tab, as its share button
  does. A kind with a tab of its own is left to that tab, by this view and its picker alike. An item whose service is
  not attached stands here saying so, its keys in the kind's place.
- **Its goals view** is two panes. The list on the left holds the goals grouped by state, `진행 중` first, `계획 중`
  next and `완료` last and folded, each row carrying its progress, with `목표 추가` at its head, `전체` (everything
  the project holds, whatever its goal) first among the rows and `미분류` at its
  end. The pane on the right stands for the chosen goal and has no title row: at its top stand the tabs `전체`,
  `Job`, `Todo` and `Issue` and a search box matching the words an entry shows, its title and number among them.
  Under them are the goal's job list, its checklist and its issues. The job list is the console's job queue rows
  (bmo-ui's `docs/console-bundles.md`, the job queue rows), handed the numbers of the items the search leaves, with
  the row menu, drag and item window of the console's own panel; it stays standing while another tab hides it, so
  `?todo=` opens an item from any tab. A console that offers no such rows leaves the job list out. `Job 추가` at the
  job list's head raises an item into that goal, its repository chosen from that goal's own. The `Todo` tab is the
  checklist: the lines of the chosen goal, or of none under `미분류`, which one who may edit ticks, takes out and
  drags into order, the drag off while a search is typed. The checklist and the issues each have their own add:
  `할 일 추가` writes a line under that goal, and the issues' add raises an issue under it. An issue shows its tags in
  their colours and takes them on and off.
  One goal still open stands chosen as the view opens, the first `진행 중`, else the first `계획 중`, else `전체`, and
  the address names it, so a link and the back
  gesture carry the same goal. On a phone the list opens over the body from a button carrying the chosen goal's
  name, and choosing closes it.
- **Its settings** hold, for one who manages the project, the list of its tags, each made, changed and deleted
  there. Under the tags stand its pipelines, where that service is installed: the default and every one by name,
  its own and the shared ones. One who may read the project sees them; one who may edit chooses the default, deletes
  its own, and makes, edits and copies them in the console's lent editor (bmo-web's `docs/web.md`, 「Lent
  editors」), which a console that lends none leaves out. A service that does not answer marks its own section alone.
  `Job 추가` offers the pipeline the job runs, the default where none is chosen. After them stand the panels other
  services offer for what a project owns there (bmo-ui's `docs/console-bundles.md`, panels), each under its own
  heading, handed the project's owner label and whether the reader may edit.
- **Its overview** holds the project's description and its context, both drawn as markdown and edited as typed, and
  a line or two about its goals leading to the goals view, and holds no list of them.
- **Adding** opens one picker over every attached source: a kind chosen by its words and icon, the
  source's find answering the words as they are typed, and a pick adds the item, its group and its note optional.
- **Every name a screen asks for is chosen, never typed:** a person, a unit, a role, a model, a repository and an
  agent are picked from searchable lists of what the reader may choose (`docs/api.md`, 「Choices」).
- **A field's own explanation stands under its control,** never between its label and the control, so two controls
  set side by side start on one line. Where a picker names a failure of one option, the notice stands the same way.
- **A running sentence of this unit's screen is read by word:** its lines turn between words, not inside one, and a
  long string with no space — a name, an address — still breaks within its box rather than overflowing it.
- **A pick's list shows the line under a name only where the name alone does not say what the choice is;** a role's
  name says it, so the role list shows none. Every such list stands as wide as the field it drops from, a line
  longer than that cut rather than widening the list.
- **A person is drawn by their name and the organisation they belong to,** with a face beside them: their picture
  where one is shown to the reader, the first letter of their name where none stands. An agent standing in the same
  list is marked as an agent beside its face.

## Events

The service publishes a stream of what changed — a project made, renamed, archived, moved; an item added, moved,
removed; a member added or changed — so the console refreshes an open screen and an agent in the project's room sees what
was filed.

## What the units it stands on answer

What this design needs of the units it stands on, each that unit's own, stated in its own documents:

- **agency: the place a seat belongs to.** Its role agents carry `place`, the one queue they take work of their own
  from; a project's queue is served by its own seats alone; and a seat of no place is let in only on a run naming
  it by its key, never counted as a candidate for a launch naming a model and a role, nor for a run naming no agent.
- **The sources: the source contract** (「Sources」), answered under `/links` of the address each attached service
  states. What a research run produces is a document of the artifact service and is linked as one; a job's work
  enters a project through its TODO queue, and what it produces is linked where it is kept; a repository stands in
  the project as one of its own (「What a project carries」).
- **bmo-web: the attachments and the owner records** (`docs/api.md`, 「Owner records」).
