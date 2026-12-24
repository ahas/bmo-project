<template>
  <!-- Who is in the project and what it carries (`docs/design.md`, 「Who owns a project」, 「What a project carries」):
       the members with the permission each holds and how, the units joined whole, the supervisors standing in its
       room and the rooms linked to it, each role marked as the reader's own or default with its workers, the declared ones and the copies of
       members' global seats, and the repositories it includes. -->
  <div class="flex flex-col gap-6 p-4 pb-(--bmo-create-room)">
    <section class="flex flex-col gap-2" aria-labelledby="project-members">
      <h2 id="project-members" class="text-sm font-medium text-highlighted">{{ $t("project.heading.members") }}</h2>
      <form v-if="managing" class="flex flex-wrap gap-2" @submit.prevent="invite">
        <div class="min-w-0 flex-1 basis-48">
          <ChoicePick v-model="person" kind="people" :empty="$t('project.message.no_people')" :without="members.map((member) => member.account)" :placeholder="$t('project.placeholder.person')" :aria-label="$t('project.placeholder.person')" />
        </div>
        <ChoiceSelect v-model="permission" :items="permissionItems" :ui="PICKER_LIST" value-key="value" class="w-28" :aria-label="$t('project.label.permission')" />
        <UButton type="submit" :label="$t('project.action.invite')" :disabled="person === ''" :loading="busy === 'invite'" />
      </form>
      <p v-if="read === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="read === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonBar class="size-8 shrink-0 rounded-full" /><span class="flex min-w-0 flex-1 flex-col"><SkeletonLine width="w-40" /><SkeletonLine width="w-24" /></span></div>
      </ContentSkeleton>
      <ul v-else class="flex flex-col">
        <li v-for="member in members" :key="member.account" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UAvatar v-bind="faceOf(people.personOf(member.account).name)" class="shrink-0" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm text-highlighted">{{ people.personOf(member.account).name }}</span>
            <span v-if="belonging(member) !== ''" class="truncate text-sm text-muted">{{ belonging(member) }}</span>
          </span>
          <UBadge color="neutral" variant="subtle" size="sm">{{ $t(`project.permission.${member.permission}`) }}</UBadge>
          <IconButton v-if="managing && member.own !== null && member.permission !== 'owner'" :label="$t('project.action.take_out')" icon="i-material-symbols-person-remove-outline" @click="takeOut(member.account)" />
        </li>
      </ul>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-units">
      <h2 id="project-units" class="text-sm font-medium text-highlighted">{{ $t("project.heading.units") }}</h2>
      <form v-if="managing" class="flex flex-wrap gap-2" @submit.prevent="join">
        <div class="min-w-0 flex-1 basis-48">
          <ChoicePick v-model="unit" kind="units" :without="units.map((joined) => joined.unit)" :placeholder="$t('project.placeholder.unit')" :aria-label="$t('project.placeholder.unit')" />
        </div>
        <ChoiceSelect v-model="unitPermission" :items="permissionItems" :ui="PICKER_LIST" value-key="value" class="w-28" :aria-label="$t('project.label.permission')" />
        <UButton type="submit" :label="$t('project.action.join')" :disabled="unit === ''" />
      </form>
      <p v-if="read === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="read === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonBar class="size-5 shrink-0 rounded" /><SkeletonLine width="w-32" /></div>
      </ContentSkeleton>
      <p v-else-if="units.length === 0" :class="[EMPTY, PROSE]">{{ $t("project.message.no_units") }}</p>
      <ul class="flex flex-col">
        <li v-for="joined in units" :key="joined.unit" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-groups-outline" class="size-5 shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate text-sm text-highlighted">{{ joined.name || joined.unit }}</span>
          <UBadge color="neutral" variant="subtle" size="sm">{{ $t(`project.permission.${joined.permission}`) }}</UBadge>
          <IconButton v-if="managing" :label="$t('project.action.take_out')" icon="i-material-symbols-group-remove-outline" @click="leave(joined.unit)" />
        </li>
      </ul>
    </section>

    <!-- The supervisors standing in the project's room: one who may edit brings in one of their own, and its owner or
         one who manages the project takes it out on its row, as the service answers. -->
    <section class="flex flex-col gap-2" aria-labelledby="project-supervisors">
      <div class="flex items-center gap-2">
        <h2 id="project-supervisors" class="min-w-0 flex-1 text-sm font-medium text-highlighted">{{ $t("project.heading.supervisors") }}</h2>
        <UButton v-if="managing && props.project.room !== null" color="neutral" variant="outline" icon="i-material-symbols-add" :label="$t('project.action.new_own_supervisor')" @click="openOwn(null)" />
      </div>
      <form v-if="editable" class="flex flex-wrap gap-2" @submit.prevent="bring">
        <div class="min-w-0 flex-1 basis-48">
          <ChoiceSelect
            v-model="supervisor"
            :items="supervisorItems"
            :ui="PICKER_LIST"
            value-key="value"
            label-key="label"
            description-key="description"
            class="w-full"
            :placeholder="$t('project.placeholder.supervisor')"
            :aria-label="$t('project.placeholder.supervisor')"
          />
        </div>
        <UButton type="submit" :label="$t('project.action.bring_supervisor')" :disabled="supervisor === '' || props.project.room === null" :loading="busy === 'bring'" />
      </form>
      <p v-if="props.project.room === null" :class="[EMPTY, PROSE]">{{ $t("project.message.room_pending") }}</p>
      <p v-else-if="supervisorsRead === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="supervisorsRead === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonBar class="size-8 shrink-0 rounded-full" /><SkeletonBar class="h-5 w-12 shrink-0 rounded" /><span class="flex min-w-0 flex-1 flex-col"><SkeletonLine width="w-40" /><SkeletonLine width="w-24" /></span></div>
      </ContentSkeleton>
      <p v-else-if="supervisors.length === 0" :class="[EMPTY, PROSE]">{{ $t("project.message.no_supervisors") }}</p>
      <ul class="flex flex-col">
        <li v-for="standing in supervisors" :key="standing.name" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UAvatar v-bind="supervisorFace(standing)" class="shrink-0" />
          <UBadge color="neutral" variant="outline" size="sm">{{ $t("project.mark.supervisor") }}</UBadge>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm text-highlighted">{{ standing.label }}</span>
            <span v-if="ownerName(standing) !== ''" class="truncate text-sm text-muted">{{ ownerName(standing) }}</span>
            <span v-if="standing.own || standing.resting || standing.apart.length > 0" class="flex flex-wrap gap-1">
              <UBadge v-if="standing.own" color="neutral" variant="subtle" size="sm">{{ $t("project.mark.own") }}</UBadge>
              <UBadge v-if="standing.resting" color="neutral" variant="subtle" size="sm">{{ $t("project.mark.resting") }}</UBadge>
              <UBadge v-if="standing.apart.length > 0" color="neutral" variant="subtle" size="sm" data-supervisor-apart>{{ $t("project.mark.apart") }}</UBadge>
            </span>
          </span>
          <template v-if="standing.own">
            <template v-if="managing">
              <IconButton :label="$t('project.action.supervisor_settings')" icon="i-material-symbols-tune" @click="openOwn(standing)" />
              <IconButton :label="$t('project.action.delete')" icon="i-material-symbols-delete-outline" :loading="busy === `delete:${standing.name}`" @click="deleteOwn(standing)" />
            </template>
          </template>
          <template v-else>
            <IconButton v-if="managing" :label="$t('project.action.supervisor_settings')" icon="i-material-symbols-tune" @click="openSettings(standing)" />
            <IconButton v-if="live && standing.removable" :label="$t('project.action.take_out')" icon="i-material-symbols-close" @click="takeOutSupervisor(standing.name)" />
          </template>
        </li>
      </ul>
      <SupervisorSettingsDialog v-if="tuned !== null" v-model:open="tuning" :project="props.project.id" :supervisor="tuned" @saved="loadSupervisors" />
      <OwnSupervisorDialog v-if="managing" v-model:open="owning" :project="props.project.id" :name="owned?.name ?? null" :label="owned?.label ?? ''" @saved="loadSupervisors" />
    </section>

    <!-- The other rooms the project's session answers in, listed, linked and unlinked by one who manages the project; the
         receiver judges whether they also govern the room. -->
    <section v-if="managing && props.project.room !== null" class="flex flex-col gap-2" aria-labelledby="project-linked-rooms">
      <h2 id="project-linked-rooms" class="text-sm font-medium text-highlighted">{{ $t("project.heading.linked_rooms") }}</h2>
      <form class="flex gap-2" @submit.prevent="linkRoom">
        <div class="min-w-0 flex-1">
          <ChoicePick v-model="room" kind="rooms" :empty="$t('project.message.no_rooms')" :without="linkedRooms.map((linked) => linked.id)" :placeholder="$t('project.placeholder.room')" :aria-label="$t('project.placeholder.room')" />
        </div>
        <UButton type="submit" :label="$t('project.action.link')" :disabled="room === ''" :loading="busy === 'link-room'" />
      </form>
      <p v-if="linkedRoomsRead === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="linkedRoomsRead === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonBar class="size-5 shrink-0 rounded" /><SkeletonLine width="w-32" /></div>
      </ContentSkeleton>
      <p v-else-if="linkedRooms.length === 0" :class="[EMPTY, PROSE]">{{ $t("project.message.no_linked_rooms") }}</p>
      <ul v-else class="flex flex-col">
        <li v-for="linked in linkedRooms" :key="linked.id" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-chat-bubble-outline" class="size-5 shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate text-sm text-highlighted">{{ linked.title || linked.id }}</span>
          <IconButton :label="$t('project.action.unlink')" icon="i-material-symbols-link-off" :loading="busy === `unlink-room:${linked.id}`" @click="unlinkRoom(linked)" />
        </li>
      </ul>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-workers">
      <h2 id="project-workers" class="text-sm font-medium text-highlighted">{{ $t("project.heading.workers") }}</h2>
      <form v-if="editable" class="flex flex-wrap gap-2" @submit.prevent="declare">
        <div class="w-40">
          <ChoicePick v-model="agentRole" kind="roles" :placeholder="$t('project.label.role')" :aria-label="$t('project.label.role')" />
        </div>
        <div class="min-w-0 flex-1 basis-48">
          <ChoicePick v-model="agentModel" kind="models" :placeholder="$t('project.placeholder.model')" :aria-label="$t('project.placeholder.model')" :empty="$t('project.message.no_models')" />
        </div>
        <UButton type="submit" :label="$t('project.action.declare')" :disabled="agentRole === '' || agentModel === ''" :loading="busy === 'declare'" />
      </form>
      <p v-if="read === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="read === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><span class="min-w-0 flex-1"><SkeletonLine width="w-24" /></span><SkeletonBar class="h-5 w-10 shrink-0 rounded" /></div>
      </ContentSkeleton>
      <p v-else-if="roleLines.length === 0" :class="[EMPTY, PROSE]">{{ $t("project.message.no_workers") }}</p>
      <ul class="flex flex-col">
        <template v-for="line in roleLines" :key="line.role">
          <li class="flex min-h-12 items-center gap-3 border-b border-default py-2" :data-role-line="line.role">
            <span class="min-w-0 flex-1 truncate text-sm font-medium text-highlighted">{{ line.label }}</span>
            <UBadge color="neutral" variant="subtle" size="sm">{{ $t(line.own ? "project.seats.own" : "project.seats.default") }}</UBadge>
          </li>
          <li v-for="worker in line.workers" :key="worker.agent" class="flex min-h-12 items-center gap-3 border-b border-default py-2 pl-4">
            <UAvatar v-bind="faceOf(worker.label ?? worker.agent, { icon: AGENT_FACE })" class="shrink-0" />
            <span class="flex shrink-0 gap-1">
              <UBadge color="neutral" variant="outline" size="sm">{{ $t("project.mark.agent") }}</UBadge>
              <UBadge v-if="worker.copiedFrom" color="neutral" variant="subtle" size="sm">{{ $t("project.mark.default") }}</UBadge>
            </span>
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate text-sm text-highlighted">{{ worker.label ?? worker.agent }}</span>
              <span class="truncate text-sm text-muted">{{ people.nameOf(worker.account) }}</span>
              <span v-if="worker.overrides.length > 0" class="flex flex-col gap-1 pt-1" data-worker-overrides>
                <span class="text-xs text-muted">{{ $t("project.override.heading") }}</span>
                <span class="flex flex-wrap gap-1">
                  <template v-for="setting in worker.overrides" :key="setting">
                    <UButton
                      v-if="editable && worker.mine"
                      color="neutral"
                      variant="subtle"
                      size="xs"
                      icon="i-material-symbols-undo"
                      :label="$t(`project.override.setting.${setting}`)"
                      :title="$t('project.override.follow')"
                      :aria-label="$t('project.override.follow_of', { name: worker.label ?? worker.agent, setting: $t(`project.override.setting.${setting}`) })"
                      :disabled="busy !== null"
                      :loading="busy === `follow:${worker.agent}:${setting}`"
                      data-worker-follow
                      @click="follow(worker.agent, setting)"
                    />
                    <UBadge v-else color="neutral" variant="subtle" size="sm">{{ $t(`project.override.setting.${setting}`) }}</UBadge>
                  </template>
                </span>
              </span>
            </span>
            <!-- This project's own rest switch: resting stops the seat asking for this project's work of its own, and
                 a job named for it still goes out on it. Taking it off is another thing. -->
            <USwitch
              v-if="editable"
              color="neutral"
              :model-value="worker.rest"
              :label="$t('project.action.rest')"
              :loading="busy === `rest:${worker.agent}`"
              :disabled="busy !== null"
              :aria-label="$t('project.action.rest_of', { name: worker.label ?? worker.agent })"
              data-worker-rest
              @update:model-value="(on: boolean) => void rest(worker.agent, on)"
            />
            <IconButton v-if="editable && !worker.copiedFrom" :label="$t('project.action.take_off')" icon="i-material-symbols-close" @click="takeOff(worker.agent)" />
          </li>
        </template>
      </ul>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-repositories">
      <h2 id="project-repositories" class="text-sm font-medium text-highlighted">{{ $t("project.heading.repositories") }}</h2>
      <form v-if="managing" class="flex gap-2" @submit.prevent="include">
        <div class="min-w-0 flex-1">
          <ChoicePick v-model="repository" kind="repositories" :without="repositories.map((included) => included.repository)" :placeholder="$t('project.placeholder.repository')" :aria-label="$t('project.placeholder.repository')" />
        </div>
        <UButton type="submit" :label="$t('project.action.include')" :disabled="repository === ''" />
      </form>
      <p v-if="read === 'failed'" :class="[EMPTY, PROSE]">{{ $t("project.message.failed") }}</p>
      <ContentSkeleton v-else-if="read === 'waiting'" list-class="flex flex-col" :label="$t('project.status.reading')">
        <div class="flex min-h-12 items-center gap-3 border-b border-default py-2"><SkeletonBar class="size-5 shrink-0 rounded" /><SkeletonLine width="w-32" /></div>
      </ContentSkeleton>
      <p v-else-if="repositories.length === 0" :class="[EMPTY, PROSE]">{{ $t("project.message.no_repositories") }}</p>
      <ul class="flex flex-col">
        <li v-for="included in repositories" :key="included.repository" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-code" class="size-5 shrink-0 text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm text-highlighted">{{ included.repository }}</span>
          </span>
          <IconButton v-if="managing" :label="$t('project.action.leave_out')" icon="i-material-symbols-close" @click="leaveOut(included.repository)" />
        </li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useAgentFaces } from "../../composables/useAgentFaces";
import { usePeople } from "../../composables/usePeople";
import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { PROSE } from "../../domain/prose";
import { faceOf, PICKER_LIST } from "../../domain/pickers";
import ChoicePick from "./ChoicePick.vue";
import OwnSupervisorDialog from "./OwnSupervisorDialog.vue";
import SupervisorSettingsDialog from "./SupervisorSettingsDialog.vue";

import type { AvatarProps } from "@nuxt/ui";
import type { Choice, JoinedUnit, LinkedRoom, Member, Project, Repository, StandingSupervisor, Supervisor, Worker } from "../../../shared/types";

// The face an agent wears where it keeps none of its own.
const AGENT_FACE = "i-material-symbols-smart-toy-outline";
// The one line a list that holds nothing says, centred where its rows would stand.
const EMPTY = "py-2 text-center text-sm text-muted";

const props = defineProps<{ project: Project }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const members = ref<Member[]>([]);
const units = ref<JoinedUnit[]>([]);
const workers = ref<Worker[]>([]);
const roles = ref<Choice[]>([]);
const supervisors = ref<StandingSupervisor[]>([]);
const supervisorChoices = ref<Supervisor[]>([]);
const supervisor = ref("");
// The supervisor whose settings stand open.
const tuned = ref<StandingSupervisor | null>(null);
const tuning = ref(false);
// The project's own supervisor the dialog changes, null while it makes one.
const owned = ref<StandingSupervisor | null>(null);
const owning = ref(false);
// Where the room's own read stands: its list waits behind a skeleton, and a read that failed says so in its place.
const supervisorsRead = ref<"waiting" | "read" | "failed">("waiting");
// Whether the view's other lists have had their first read; until then each stands as a skeleton.
const read = ref<"waiting" | "read" | "failed">("waiting");
const repositories = ref<Repository[]>([]);
const people = usePeople();
const lentFace = useAgentFaces();
const person = ref("");
const busy = ref<string | null>(null);
const permission = ref("edit");
const unit = ref("");
const unitPermission = ref("read");
const agentRole = ref("coder");
const agentModel = ref("");
const repository = ref("");
const linkedRooms = ref<LinkedRoom[]>([]);
const linkedRoomsRead = ref<"waiting" | "read" | "failed">("waiting");
const room = ref("");

const live = computed(() => props.project.archivedAt === null);
const editable = computed(() => live.value && reaches(props.project.access, "edit"));
const managing = computed(() => live.value && reaches(props.project.access, "manage"));
const permissionItems = computed(() => (["read", "edit", "manage"] as const).map((value) => ({ label: t(`project.permission.${value}`), value })));

// Every role, and any a worker still stands under that agency answers no more, each with its workers. A role is the
// reader's own where they declared one of its workers; it is default otherwise, their copies not counting.
const roleLines = computed(() => {
  const labels = new Map(roles.value.map((role) => [role.value, role.label]));
  for (const worker of workers.value) if (!labels.has(worker.role)) labels.set(worker.role, worker.role);

  return [...labels].map(([role, label]) => {
    const under = workers.value.filter((worker) => worker.role === role);
    return { role, label, own: under.some((worker) => worker.mine && !worker.copiedFrom), workers: under };
  });
});

// A supervisor's face is the picture the console lends, failing that its own icon, failing that the mark of an agent.
function supervisorFace(shown: Supervisor): AvatarProps {
  return lentFace(shown.name, shown.label) ?? { icon: shown.icon ?? AGENT_FACE, alt: shown.label };
}

// Whose a supervisor is: the person's name as the console's directory answers it, or the unit's name.
function ownerName(shown: Supervisor): string {
  if (shown.owner === null) return "";
  return shown.owner.kind === "person" ? people.nameOf(shown.owner.account) : shown.owner.name;
}

// The supervisors the reader owns, those already in the room left out, each with its face and whose it is under its name.
const supervisorItems = computed(() =>
  supervisorChoices.value
    .filter((choice) => !supervisors.value.some((standing) => standing.name === choice.name))
    .map((choice) => ({ value: choice.name, label: choice.label, description: ownerName(choice), avatar: supervisorFace(choice) }))
);

// The line under a member: the organisation they belong to, and the units they came in through where they came in
// through any. Empty where the directory has answered neither.
function belonging(member: Member): string {
  const { organization } = people.personOf(member.account);
  const through = member.via.length > 0 ? [t("project.label.via", { units: member.via.join(", ") })] : [];

  return [organization, ...through].filter((part) => part.length > 0).join(" · ");
}

async function load(): Promise<void> {
  try {
    const id = props.project.id;
    const [m, u, w, r, c] = await Promise.all([api.members(id), api.units(id), api.workers(id), api.repositories(id), api.choices("roles"), loadSupervisors()]);
    members.value = m.items;
    units.value = u.items;
    workers.value = w.items;
    repositories.value = r.items;
    roles.value = c.items;
    read.value = "read";
  } catch (error) {
    if (read.value === "waiting") read.value = "failed";
    failed(error);
  }
}

async function act(run: () => Promise<unknown>, clear: () => void): Promise<void> {
  if (await attempt(run)) {
    clear();
    await load();
  }
}

async function invite(): Promise<void> {
  busy.value = "invite";
  await act(
    () => api.setMember(props.project.id, person.value, permission.value),
    () => (person.value = "")
  );
  busy.value = null;
}
const takeOut = (who: string) => act(() => api.setMember(props.project.id, who, "none"), () => {});
const join = () => act(() => api.joinUnit(props.project.id, unit.value, unitPermission.value), () => (unit.value = ""));
const leave = (which: string) => act(() => api.leaveUnit(props.project.id, which), () => {});
async function bring(): Promise<void> {
  busy.value = "bring";
  await act(
    () => api.bringSupervisor(props.project.id, supervisor.value),
    () => (supervisor.value = "")
  );
  busy.value = null;
}
const takeOutSupervisor = (name: string) => act(() => api.takeOutSupervisor(props.project.id, name), () => {});

function openSettings(standing: StandingSupervisor): void {
  tuned.value = standing;
  tuning.value = true;
}

function openOwn(standing: StandingSupervisor | null): void {
  owned.value = standing;
  owning.value = true;
}

async function deleteOwn(standing: StandingSupervisor): Promise<void> {
  const asked = { title: t("project.question.delete_supervisor"), item: standing.label, effect: t("project.question.delete_supervisor_effect"), confirm: t("project.action.delete") };
  if (!(await askQuestion(asked))) return;
  busy.value = `delete:${standing.name}`;
  await act(() => api.removeOwnSupervisor(props.project.id, standing.name), () => {});
  busy.value = null;
}

// The room's supervisors are read on their own, so a receiver that does not answer leaves the rest of the view
// standing; their empty line waits for the answer.
async function loadSupervisors(): Promise<void> {
  try {
    supervisors.value = (await api.supervisors(props.project.id)).items;
    supervisorsRead.value = "read";
  } catch (error) {
    if (supervisorsRead.value === "waiting") supervisorsRead.value = "failed";
    failed(error);
  }
}

// Read on their own, as the supervisors are, and only for one who manages the project.
async function loadLinkedRooms(): Promise<void> {
  if (!managing.value || props.project.room === null) return;
  try {
    linkedRooms.value = (await api.linkedRooms(props.project.id)).items;
    linkedRoomsRead.value = "read";
  } catch (error) {
    if (linkedRoomsRead.value === "waiting") linkedRoomsRead.value = "failed";
    failed(error);
  }
}

async function linkRoom(): Promise<void> {
  busy.value = "link-room";
  if (await attempt(() => api.linkRoom(props.project.id, room.value))) {
    room.value = "";
    await loadLinkedRooms();
  }
  busy.value = null;
}
async function unlinkRoom(linked: LinkedRoom): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.unlink_room"), item: linked.title || linked.id, confirm: t("project.action.unlink") }))) return;
  busy.value = `unlink-room:${linked.id}`;
  if (await attempt(() => api.unlinkRoom(props.project.id, linked.id))) await loadLinkedRooms();
  busy.value = null;
}

// The choices are read only for one who may bring a supervisor in, the one the service lets read them.
async function loadChoices(): Promise<void> {
  if (!editable.value) return;
  try {
    supervisorChoices.value = (await api.supervisorChoices(props.project.id)).items;
  } catch (error) {
    failed(error);
  }
}

async function declare(): Promise<void> {
  busy.value = "declare";
  await act(
    () => api.declareWorker(props.project.id, { role: agentRole.value.trim(), settings: { model: agentModel.value.trim() } }),
    () => (agentModel.value = "")
  );
  busy.value = null;
}
const takeOff = (name: string) => act(() => api.takeOffWorker(props.project.id, name), () => {});
async function rest(name: string, on: boolean): Promise<void> {
  busy.value = `rest:${name}`;
  await act(() => api.restWorker(props.project.id, name, on), () => {});
  busy.value = null;
}
async function follow(name: string, setting: string): Promise<void> {
  busy.value = `follow:${name}:${setting}`;
  await act(() => api.followWorker(props.project.id, name, [setting]), () => {});
  busy.value = null;
}
const include = () => act(() => api.include(props.project.id, repository.value), () => (repository.value = ""));
const leaveOut = (name: string) => act(() => api.leaveOut(props.project.id, name), () => {});

onMounted(() => {
  void load();
  void loadChoices();
  void loadLinkedRooms();
});
</script>
