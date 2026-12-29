<template>
  <!-- The supervisors standing in the project's room and the rooms linked to it (`docs/design.md`, 「What a project
       carries」). -->
  <div class="flex flex-col gap-6">
    <!-- The supervisors standing in the project's room: one who may edit brings in one of their own, and its owner or
         one who manages the project takes it out on its row, as the service answers. -->
    <section class="flex flex-col gap-2" aria-labelledby="project-supervisors">
      <div class="flex justify-end">
        <h2 id="project-supervisors" class="sr-only">{{ $t("project.heading.supervisors") }}</h2>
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
      <EmptyState v-else-if="supervisors.length === 0" class="py-2" :text="$t('project.message.no_supervisors')" />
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
      <EmptyState v-else-if="linkedRooms.length === 0" class="py-2" :text="$t('project.message.no_linked_rooms')" />
      <ul v-else class="flex flex-col">
        <li v-for="linked in linkedRooms" :key="linked.id" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-chat-bubble-outline" class="size-5 shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate text-sm text-highlighted">{{ linked.title || linked.id }}</span>
          <IconButton :label="$t('project.action.unlink')" icon="i-material-symbols-link-off" :loading="busy === `unlink-room:${linked.id}`" @click="unlinkRoom(linked)" />
        </li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import EmptyState from "bmo-ui/app/components/EmptyState.vue";
import IconButton from "bmo-ui/app/components/IconButton.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import SkeletonLine from "bmo-ui/app/components/SkeletonLine.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useAgentFaces } from "../../composables/useAgentFaces";
import { usePeople } from "../../composables/usePeople";
import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { EMPTY, PROSE } from "../../domain/prose";
import { PICKER_LIST } from "../../domain/pickers";
import ChoicePick from "./ChoicePick.vue";
import OwnSupervisorDialog from "./OwnSupervisorDialog.vue";
import SupervisorSettingsDialog from "./SupervisorSettingsDialog.vue";

import type { AvatarProps } from "@nuxt/ui";
import type { LinkedRoom, Project, StandingSupervisor, Supervisor } from "../../../shared/types";

// The face a supervisor wears where it keeps none of its own.
const AGENT_FACE = "i-material-symbols-smart-toy-outline";

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the lists are read again. */
  stamp: number;
}>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();
const people = usePeople();
const lentFace = useAgentFaces();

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
const busy = ref<string | null>(null);
const linkedRooms = ref<LinkedRoom[]>([]);
const linkedRoomsRead = ref<"waiting" | "read" | "failed">("waiting");
const room = ref("");

const live = computed(() => props.project.archivedAt === null);
const editable = computed(() => props.project.archivedAt === null && reaches(props.project.access, "edit"));
const managing = computed(() => props.project.archivedAt === null && reaches(props.project.access, "manage"));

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

async function act(run: () => Promise<unknown>, clear: () => void): Promise<void> {
  if (await attempt(run)) {
    clear();
    await loadSupervisors();
  }
}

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

// Their empty line waits for the answer.
async function loadSupervisors(): Promise<void> {
  try {
    supervisors.value = (await api.supervisors(props.project.id)).items;
    supervisorsRead.value = "read";
  } catch (error) {
    if (supervisorsRead.value === "waiting") supervisorsRead.value = "failed";
    failed(error);
  }
}

// Read only for one who manages the project.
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

function load(): void {
  void loadSupervisors();
  void loadChoices();
  void loadLinkedRooms();
}

// A restored project's choices and linked rooms are first read as its reader comes to act on them.
watch([() => props.stamp, editable, managing], load);
onMounted(load);
</script>
