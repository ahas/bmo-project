<template>
  <!-- What the project's room lays over one supervisor's settings (`docs/design.md`, 「What a project carries」). -->
  <SettingsDialog v-model:open="open" :title="props.supervisor.label" :description="$t('project.hint.settings_scope')" :dirty="dirty">
    <p v-if="state === 'failed'" class="py-2 text-center text-sm text-muted">{{ $t("project.message.failed") }}</p>
    <template v-else-if="read === null || form === null">
      <div v-for="setting in SETTINGS" :key="setting" class="flex flex-col gap-1">
        <span class="text-sm font-medium text-default">{{ $t(`project.setting.${setting}`) }}</span>
        <ContentSkeleton :label="$t('project.status.reading')">
          <SkeletonBar class="w-full rounded-md" :class="setting === 'instructions' ? 'h-20' : 'h-8'" />
        </ContentSkeleton>
      </div>
    </template>
    <template v-else>
      <LaidField field="instructions" :label="$t('project.setting.instructions')" :own="form.instructions.trim() !== ''" :help="$t('project.hint.instructions')" @follow="form.instructions = ''">
        <GrowingTextarea v-model="form.instructions" class="w-full" :rows="3" :aria-label="$t('project.setting.instructions')" />
      </LaidField>

      <LaidField field="model" :label="$t('project.setting.model')" :own="form.model !== null" :help="modelHelp" @follow="takeModel(null)">
        <ChoiceSelect
          :model-value="form.model === null ? undefined : keyOf(form.model)"
          :items="modelItems"
          :ui="PICKER_LIST"
          value-key="value"
          class="w-full"
          :loading="models === null"
          :placeholder="said(read.model.supervisor)"
          :aria-label="$t('project.setting.model')"
          @update:model-value="(key: string) => takeModel(choiceOf(key))"
        />
      </LaidField>

      <LaidField field="effort" :label="$t('project.setting.effort')" :own="form.effort !== null" :help="form.effort === null ? undefined : $t('project.hint.supervisor_value', { value: supervisorEffort })" @follow="form.effort = null">
        <ChoiceSelect
          :model-value="form.effort ?? undefined"
          :items="effortItems"
          :ui="PICKER_LIST"
          value-key="value"
          class="w-full"
          :loading="models === null"
          :placeholder="effortFollowed"
          :aria-label="$t('project.setting.effort')"
          @update:model-value="(effort: string) => form && (form.effort = effort)"
        />
      </LaidField>

      <LaidField v-for="kind in KINDS" :key="kind" list :field="kind" :label="$t(`project.setting.${kind}`)" :own="form[kind].some((change) => change !== null)" @follow="followKind(kind)">
        <p v-if="listed(kind).length === 0" class="py-2 text-center text-sm text-muted">{{ $t(`project.message.no_${kind}`) }}</p>
        <div v-else class="flex flex-col gap-2 py-1">
          <USwitch
            v-for="{ item, at } in listed(kind)"
            :key="`${item.builtIn}:${item.name}`"
            color="neutral"
            :model-value="handed(item, form[kind][at] ?? null)"
            :label="item.name"
            :description="item.builtIn ? $t('project.status.built_in') : undefined"
            :ui="SWITCH_WORDS"
            :data-extension="kind"
            @update:model-value="(on: boolean) => form && (form[kind][at] = changeFor(item, on))"
          />
        </div>
      </LaidField>

      <div class="flex justify-end">
        <UButton
          color="neutral"
          variant="outline"
          icon="i-material-symbols-restart-alt"
          :label="$t('project.action.follow_supervisor_all')"
          :disabled="!apart || busy !== null"
          :loading="busy === 'follow'"
          data-follow-all
          @click="followAll"
        />
      </div>
    </template>

    <template #footer>
      <UButton :label="$t('common.action.save')" :disabled="!dirty || busy !== null" :loading="busy === 'save'" @click="save" />
    </template>
  </SettingsDialog>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import ChoiceSelect from "bmo-ui/app/components/ChoiceSelect.vue";
import ContentSkeleton from "bmo-ui/app/components/ContentSkeleton.vue";
import GrowingTextarea from "bmo-ui/app/components/GrowingTextarea.vue";
import SettingsDialog from "bmo-ui/app/components/SettingsDialog.vue";
import SkeletonBar from "bmo-ui/app/components/SkeletonBar.vue";
import { askQuestion } from "bmo-ui/app/domain/question";

import { useProject } from "../../composables/useProject";
import { PICKER_LIST } from "../../domain/pickers";
import { changeFor, changeOf, followedEffort, formOf, handed } from "../../domain/settings";
import LaidField from "./LaidField.vue";

import type { ModelChoice, Supervisor, SupervisorModels, SupervisorSettings } from "../../../shared/types";
import type { SettingsForm } from "../../domain/settings";

const KINDS = ["skills", "mcp"] as const;
type Kind = (typeof KINDS)[number];
const SETTINGS = ["instructions", "model", "effort", ...KINDS] as const;
// A skill's or a server's name is one long word, which breaks rather than run past the dialog.
const SWITCH_WORDS = { wrapper: "min-w-0", label: "break-all" };
// The refusals whose pack words speak of a project rather than of its settings.
const REFUSALS = { "not-found": "project.message.setting_gone", forbidden: "project.message.setting_forbidden" };

const props = defineProps<{ project: string; supervisor: Supervisor }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ saved: [] }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const read = ref<SupervisorSettings | null>(null);
const form = ref<SettingsForm | null>(null);
const models = ref<SupervisorModels | null>(null);
const state = ref<"reading" | "failed">("reading");
const busy = ref<"save" | "follow" | null>(null);
// Which opening a read answers, so a late answer for another supervisor is let fall.
let opening = 0;

const dirty = computed(() => read.value !== null && form.value !== null && Object.keys(changeOf(read.value, form.value)).length > 0);
const apart = computed(() => Object.values(read.value?.origins ?? {}).includes("own"));

const said = (choice: ModelChoice | null): string => (choice === null ? "" : `${choice.provider} · ${choice.model}`);
const keyOf = (choice: ModelChoice): string => JSON.stringify([choice.provider, choice.model]);
function choiceOf(key: string): ModelChoice {
  const [provider, model] = JSON.parse(key) as [string, string];
  return { provider, model };
}

// The models offered, the one set kept among them where it is offered no more.
const modelItems = computed(() => {
  const offered = (models.value?.providers ?? []).flatMap((held) => held.models.map((model) => ({ provider: held.provider, model: model.id })));
  const set = form.value?.model;
  if (set && !offered.some((one) => keyOf(one) === keyOf(set))) offered.unshift(set);
  return offered.map((choice) => ({ value: keyOf(choice), label: said(choice) }));
});

const modelHelp = computed(() => {
  const unread = (models.value?.providers ?? []).filter((held) => held.unread !== null).map((held) => held.provider);
  const lines = [
    form.value?.model ? t("project.hint.supervisor_value", { value: said(read.value?.model.supervisor ?? null) }) : "",
    unread.length > 0 ? t("project.hint.unread_models", { providers: unread.join(", ") }) : ""
  ];
  return lines.filter((line) => line !== "").join(" · ") || undefined;
});

const supervisorEffort = computed(() => read.value?.effort.supervisor ?? t("project.status.default_effort"));

const effortFollowed = computed(() => {
  const held = read.value;
  if (held === null) return "";
  // A model's own default level is not known, so the field then stands empty.
  return followedEffort(held, models.value, form.value?.model ?? held.model.supervisor) ?? "";
});

function effortsOf(choice: ModelChoice | null): string[] {
  const held = models.value?.providers.find((one) => one.provider === choice?.provider)?.models.find((model) => model.id === choice?.model);
  return (held?.efforts ?? []).filter((effort): effort is string => effort !== null);
}

const effortItems = computed(() => effortsOf(form.value?.model ?? read.value?.model.supervisor ?? null).map((effort) => ({ value: effort, label: effort })));

// An effort set here that the model taken does not have goes back to the supervisor's.
function takeModel(choice: ModelChoice | null): void {
  if (form.value === null) return;
  form.value.model = choice;
  const effort = form.value.effort;
  if (effort !== null && models.value !== null && !effortsOf(choice ?? read.value?.model.supervisor ?? null).includes(effort)) form.value.effort = null;
}

// What the supervisor does not use is listed for one who may add it, and where the room already set it.
function listed(kind: Kind) {
  const held = read.value;
  if (held === null) return [];
  return held[kind].map((item, at) => ({ item, at })).filter(({ item }) => item.supervisor || item.change !== null || held.mayAdd);
}

function followKind(kind: Kind): void {
  if (form.value !== null) form.value[kind] = form.value[kind].map(() => null);
}

function take(settings: SupervisorSettings): void {
  read.value = settings;
  form.value = formOf(settings);
}

async function load(): Promise<void> {
  const mine = ++opening;
  read.value = null;
  form.value = null;
  models.value = null;
  state.value = "reading";
  const name = props.supervisor.name;
  try {
    const settings = await api.supervisorSettings(props.project, name);
    if (mine !== opening) return;
    take(settings);
  } catch (error) {
    if (mine !== opening) return;
    state.value = "failed";
    failed(error, REFUSALS);
    return;
  }
  try {
    const offered = await api.supervisorModels(props.project, name);
    if (mine === opening) models.value = offered;
  } catch (error) {
    if (mine !== opening) return;
    models.value = { providers: [] };
    failed(error, REFUSALS);
  }
}

watch(
  open,
  (now) => {
    if (now) void load();
  },
  { immediate: true }
);

async function save(): Promise<void> {
  if (read.value === null || form.value === null) return;
  busy.value = "save";
  const change = changeOf(read.value, form.value);
  const saving = async () => take(await api.changeSupervisorSettings(props.project, props.supervisor.name, change));
  if (await attempt(saving, t("project.message.saved"), REFUSALS)) {
    open.value = false;
    emit("saved");
  }
  busy.value = null;
}

async function followAll(): Promise<void> {
  const asked = { title: t("project.question.follow_all"), item: props.supervisor.label, effect: t("project.question.follow_all_effect"), confirm: t("project.action.follow_supervisor_all") };
  if (!(await askQuestion(asked))) return;
  busy.value = "follow";
  if (await attempt(() => api.forgetSupervisorSettings(props.project, props.supervisor.name), t("project.message.saved"), REFUSALS)) {
    emit("saved");
    await load();
  }
  busy.value = null;
}
</script>
