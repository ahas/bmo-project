<template>
  <!-- Who is in the project and what it carries (`docs/design.md`, 「Who owns a project」, 「What a project carries」):
       the members with the permission each holds and how, the units joined whole, the workers each member declared
       for the project, and the repositories it includes. -->
  <div class="flex flex-col gap-6 p-4 pb-(--bmo-create-room)">
    <section class="flex flex-col gap-2" aria-labelledby="project-members">
      <h2 id="project-members" class="font-medium text-highlighted">{{ $t("project.heading.members") }}</h2>
      <form v-if="managing" class="flex flex-wrap gap-2" @submit.prevent="find">
        <UInput v-model="words" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.person')" :aria-label="$t('project.placeholder.person')" />
        <ChoiceSelect v-model="permission" :items="permissionItems" value-key="value" class="w-28" :aria-label="$t('project.label.permission')" />
        <UButton type="submit" color="neutral" variant="outline" icon="i-material-symbols-search" :label="$t('project.action.find')" :disabled="words.trim().length === 0" :loading="finding" />
      </form>
      <ul v-if="found.length" class="flex flex-col rounded border border-default">
        <li v-for="person in found" :key="person.user" class="flex min-h-12 items-center gap-3 px-3 py-2">
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-highlighted">{{ person.name }}</span>
            <span class="truncate text-sm text-muted">{{ person.organization }}<template v-if="person.jobTitle"> · {{ person.jobTitle }}</template></span>
          </span>
          <UButton size="sm" :label="$t('project.action.invite')" :loading="busy === person.user" @click="invite(person.user)" />
        </li>
      </ul>
      <p v-else-if="searched" class="text-sm text-muted">{{ $t("common.status.no_match") }}</p>
      <ul class="flex flex-col">
        <li v-for="member in members" :key="member.account" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-person-outline" class="size-5 shrink-0 text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-highlighted">{{ people.nameOf(member.account) }}</span>
            <span v-if="member.via.length" class="truncate text-sm text-muted">{{ $t("project.label.via", { units: member.via.join(", ") }) }}</span>
          </span>
          <UBadge color="neutral" variant="subtle" size="sm">{{ $t(`project.permission.${member.permission}`) }}</UBadge>
          <IconButton v-if="managing && member.own !== null && member.permission !== 'owner'" :label="$t('project.action.take_out')" icon="i-material-symbols-person-remove-outline" @click="takeOut(member.account)" />
        </li>
      </ul>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-units">
      <h2 id="project-units" class="font-medium text-highlighted">{{ $t("project.heading.units") }}</h2>
      <form v-if="managing" class="flex flex-wrap gap-2" @submit.prevent="join">
        <UInput v-model="unit" class="min-w-0 flex-1" inputmode="numeric" :placeholder="$t('project.placeholder.unit')" :aria-label="$t('project.placeholder.unit')" />
        <ChoiceSelect v-model="unitPermission" :items="permissionItems" value-key="value" class="w-28" :aria-label="$t('project.label.permission')" />
        <UButton type="submit" :label="$t('project.action.join')" :disabled="unit.trim().length === 0" />
      </form>
      <p v-if="units.length === 0" class="text-sm text-muted">{{ $t("project.message.no_units") }}</p>
      <ul class="flex flex-col">
        <li v-for="joined in units" :key="joined.unit" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-groups-outline" class="size-5 shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate text-highlighted">{{ joined.name || joined.unit }}</span>
          <UBadge color="neutral" variant="subtle" size="sm">{{ $t(`project.permission.${joined.permission}`) }}</UBadge>
          <IconButton v-if="managing" :label="$t('project.action.take_out')" icon="i-material-symbols-group-remove-outline" @click="leave(joined.unit)" />
        </li>
      </ul>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-workers">
      <h2 id="project-workers" class="font-medium text-highlighted">{{ $t("project.heading.workers") }}</h2>
      <form v-if="editable" class="flex flex-wrap gap-2" @submit.prevent="declare">
        <UInput v-model="agentRole" class="w-28" :placeholder="$t('project.label.role')" :aria-label="$t('project.label.role')" />
        <UInput v-model="agentModel" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.model')" :aria-label="$t('project.placeholder.model')" />
        <UInput v-model="agent" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.agent')" :aria-label="$t('project.placeholder.agent')" />
        <UButton type="submit" :label="$t('project.action.declare')" :disabled="agentRole.trim().length === 0 || (agent.trim().length === 0 && agentModel.trim().length === 0)" />
      </form>
      <p v-if="workers.length === 0" class="text-sm text-muted">{{ $t("project.message.no_workers") }}</p>
      <ul class="flex flex-col">
        <li v-for="worker in workers" :key="worker.agent" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-smart-toy-outline" class="size-5 shrink-0 text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-highlighted">{{ worker.agent }}</span>
            <span class="truncate text-sm text-muted">{{ worker.role }} · {{ people.nameOf(worker.account) }}</span>
          </span>
          <IconButton v-if="editable" :label="$t('project.action.take_off')" icon="i-material-symbols-close" @click="takeOff(worker.agent)" />
        </li>
      </ul>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-repositories">
      <h2 id="project-repositories" class="font-medium text-highlighted">{{ $t("project.heading.repositories") }}</h2>
      <form v-if="managing" class="flex gap-2" @submit.prevent="include">
        <UInput v-model="repository" class="min-w-0 flex-1" :placeholder="$t('project.placeholder.repository')" :aria-label="$t('project.placeholder.repository')" />
        <UButton type="submit" :label="$t('project.action.include')" :disabled="repository.trim().length === 0" />
      </form>
      <p v-if="repositories.length === 0" class="text-sm text-muted">{{ $t("project.message.no_repositories") }}</p>
      <ul class="flex flex-col">
        <li v-for="included in repositories" :key="included.repository" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-code" class="size-5 shrink-0 text-muted" />
          <span class="flex min-w-0 flex-1 flex-col">
            <a v-if="included.resolved?.path" :href="included.resolved.path" class="truncate text-highlighted underline-offset-2 hover:underline">{{ included.repository }}</a>
            <span v-else class="truncate text-highlighted">{{ included.repository }}</span>
            <span v-if="included.resolved?.summary" class="truncate text-sm text-muted">{{ included.resolved.summary }}</span>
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
import IconButton from "bmo-ui/app/components/IconButton.vue";

import { usePeople } from "../../composables/usePeople";
import { reaches, useProject } from "../../composables/useProject";

import type { Person } from "../../composables/usePeople";

import type { JoinedUnit, Member, Project, Repository, Worker } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const members = ref<Member[]>([]);
const units = ref<JoinedUnit[]>([]);
const workers = ref<Worker[]>([]);
const repositories = ref<Repository[]>([]);
const people = usePeople();
const words = ref("");
const found = ref<Person[]>([]);
const finding = ref(false);
const searched = ref(false);
const busy = ref<string | null>(null);
const permission = ref("edit");
const unit = ref("");
const unitPermission = ref("read");
const agent = ref("");
const agentRole = ref("coder");
const agentModel = ref("");
const repository = ref("");

const live = computed(() => props.project.archivedAt === null);
const editable = computed(() => live.value && reaches(props.project.access, "edit"));
const managing = computed(() => live.value && reaches(props.project.access, "manage"));
const permissionItems = computed(() => (["read", "edit", "manage"] as const).map((value) => ({ label: t(`project.permission.${value}`), value })));

async function load(): Promise<void> {
  try {
    const id = props.project.id;
    const [m, u, w, r] = await Promise.all([api.members(id), api.units(id), api.workers(id), api.repositories(id)]);
    members.value = m.items;
    units.value = u.items;
    workers.value = w.items;
    repositories.value = r.items;
  } catch (error) {
    failed(error);
  }
}

async function act(run: () => Promise<unknown>, clear: () => void): Promise<void> {
  if (await attempt(run)) {
    clear();
    await load();
  }
}

async function find(): Promise<void> {
  finding.value = true;
  try {
    found.value = await people.search(words.value);
    searched.value = true;
  } catch (error) {
    failed(error);
  } finally {
    finding.value = false;
  }
}

async function invite(user: string): Promise<void> {
  busy.value = user;
  await act(
    () => api.setMember(props.project.id, user, permission.value),
    () => {
      found.value = found.value.filter((person) => person.user !== user);
    }
  );
  busy.value = null;
}
const takeOut = (who: string) => act(() => api.setMember(props.project.id, who, "none"), () => {});
const join = () => act(() => api.joinUnit(props.project.id, unit.value.trim(), unitPermission.value), () => (unit.value = ""));
const leave = (which: string) => act(() => api.leaveUnit(props.project.id, which), () => {});
const declare = () =>
  act(
    () =>
      api.declareWorker(props.project.id, {
        role: agentRole.value.trim(),
        ...(agent.value.trim() ? { agent: agent.value.trim() } : { settings: { model: agentModel.value.trim() } })
      }),
    () => {
      agent.value = "";
      agentModel.value = "";
    }
  );
const takeOff = (name: string) => act(() => api.takeOffWorker(props.project.id, name), () => {});
const include = () => act(() => api.include(props.project.id, repository.value.trim()), () => (repository.value = ""));
const leaveOut = (name: string) => act(() => api.leaveOut(props.project.id, name), () => {});

onMounted(load);
</script>
