<template>
  <!-- Handing the project over, and archiving, restoring and deleting it (`docs/design.md`, 「Keeping them in step」). -->
  <div class="flex flex-col gap-6">
    <section v-if="handing" class="flex flex-col gap-2" aria-labelledby="project-handover">
      <h2 id="project-handover" class="text-sm font-medium text-highlighted">{{ $t("project.heading.handover") }}</h2>
      <form class="flex gap-2" @submit.prevent="handover">
        <div class="min-w-0 flex-1">
          <ChoicePick v-model="heir" kind="people" :empty="$t('project.message.no_people')" :placeholder="$t('project.placeholder.account')" :aria-label="$t('project.placeholder.account')" />
        </div>
        <UButton type="submit" color="neutral" variant="outline" :label="$t('project.action.handover')" :disabled="heir === ''" :loading="busy === 'handover'" />
      </form>
    </section>

    <section class="flex flex-col gap-2" aria-labelledby="project-keeping">
      <h2 id="project-keeping" :class="handing ? 'text-sm font-medium text-highlighted' : 'sr-only'">{{ $t("project.heading.keeping") }}</h2>
      <div class="flex flex-wrap gap-2">
        <UButton v-if="managing" color="neutral" variant="outline" icon="i-material-symbols-inventory-2-outline" :label="$t('project.action.archive')" :loading="busy === 'archive'" @click="put(archive)" />
        <UButton v-if="restorable" color="neutral" variant="outline" icon="i-material-symbols-unarchive-outline" :label="$t('project.action.restore')" :loading="busy === 'restore'" @click="put(restore)" />
        <UButton v-if="props.project.access === 'owner'" color="error" variant="outline" icon="i-material-symbols-delete-outline" :label="$t('project.action.delete')" :loading="busy === 'delete'" @click="deleteProject" />
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useKeeping } from "../../composables/useKeeping";
import { useProject } from "../../composables/useProject";
import { reaches } from "../../domain/access";
import ChoicePick from "./ChoicePick.vue";

import type { Project } from "../../../shared/types";

const props = defineProps<{ project: Project }>();

const emit = defineEmits<{ changed: []; deleted: [] }>();

const { t } = useI18n();
const { api, attempt } = useProject();

// The act under way, whose button spins until it ends.
const busy = ref<string | null>(null);

async function busied(name: string, run: () => Promise<boolean>): Promise<boolean> {
  busy.value = name;
  try {
    return await run();
  } finally {
    busy.value = null;
  }
}

const managing = computed(() => props.project.archivedAt === null && reaches(props.project.access, "manage"));
const restorable = computed(() => props.project.archivedAt !== null && reaches(props.project.access, "manage"));
const heir = ref("");
const handing = computed(() => props.project.archivedAt === null && props.project.access === "owner" && props.project.owner.kind === "person");

async function handover(): Promise<void> {
  if (!(await askQuestion({ title: t("project.question.handover"), item: heir.value.trim(), confirm: t("project.action.handover") }))) return;
  if (await busied("handover", () => attempt(() => api.handover(props.project.id, heir.value.trim())))) emit("changed");
}

const { archive, restore, remove } = useKeeping(busied);

async function put(act: (project: Project) => Promise<boolean>): Promise<void> {
  if (await act(props.project)) emit("changed");
}

async function deleteProject(): Promise<void> {
  if (await remove(props.project)) emit("deleted");
}
</script>
