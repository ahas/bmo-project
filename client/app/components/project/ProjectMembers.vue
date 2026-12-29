<template>
  <!-- Who is in the project (`docs/design.md`, 「Who owns a project」): the members with the permission each holds and
       how, and the units joined whole. -->
  <div class="flex flex-col gap-6">
    <section class="flex flex-col gap-2" aria-labelledby="project-members">
      <h2 id="project-members" class="sr-only">{{ $t("project.heading.members") }}</h2>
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

    <section v-if="managing || read !== 'read' || units.length > 0" class="flex flex-col gap-2" aria-labelledby="project-units">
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
      <EmptyState v-else-if="units.length === 0" class="py-2" :text="$t('project.message.no_units')" />
      <ul class="flex flex-col">
        <li v-for="joined in units" :key="joined.unit" class="flex min-h-12 items-center gap-3 border-b border-default py-2">
          <UIcon name="i-material-symbols-groups-outline" class="size-5 shrink-0 text-muted" />
          <span class="min-w-0 flex-1 truncate text-sm text-highlighted">{{ joined.name || joined.unit }}</span>
          <UBadge color="neutral" variant="subtle" size="sm">{{ $t(`project.permission.${joined.permission}`) }}</UBadge>
          <IconButton v-if="managing" :label="$t('project.action.take_out')" icon="i-material-symbols-group-remove-outline" @click="leave(joined.unit)" />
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

import { usePeople } from "../../composables/usePeople";
import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import { EMPTY, PROSE } from "../../domain/prose";
import { faceOf, PICKER_LIST } from "../../domain/pickers";
import ChoicePick from "./ChoicePick.vue";

import type { JoinedUnit, Member, Project } from "../../../shared/types";

const props = defineProps<{
  project: Project;
  /** Bumped on each read of the project after a change, on which the lists are read again. */
  stamp: number;
}>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();
const people = usePeople();

const members = ref<Member[]>([]);
const units = ref<JoinedUnit[]>([]);
// Whether the lists have had their first read; until then each stands as a skeleton.
const read = ref<"waiting" | "read" | "failed">("waiting");
const person = ref("");
const busy = ref<string | null>(null);
const permission = ref("edit");
const unit = ref("");
const unitPermission = ref("read");

const managing = computed(() => props.project.archivedAt === null && reaches(props.project.access, "manage"));
const permissionItems = computed(() => (["read", "edit", "manage"] as const).map((value) => ({ label: t(`project.permission.${value}`), value })));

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
    const [m, u] = await Promise.all([api.members(id), api.units(id)]);
    members.value = m.items;
    units.value = u.items;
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

watch(() => props.stamp, load);
onMounted(load);
</script>
