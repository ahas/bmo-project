<template>
  <!-- A supervisor the project alone holds, made or changed (`docs/design.md`, 「What a project carries」). Only its
       maker adds to what it is handed, so for another an item that is off is locked. The shared select's type takes
       the library's `clear` only as false, so it is bound as a plain object. -->
  <SettingsDialog v-model:open="open" :title="props.name === null ? $t('project.title_own_supervisor') : (read?.label ?? props.label)" :dirty="dirty">
    <p v-if="state === 'failed'" class="py-2 text-center text-sm text-muted">{{ $t("project.message.failed") }}</p>
    <ContentSkeleton v-else-if="form === null || choices === null" :label="$t('project.status.reading')">
      <div class="flex flex-col gap-4">
        <SkeletonBar v-for="at in 4" :key="at" class="h-8 w-full rounded-md" />
      </div>
    </ContentSkeleton>
    <template v-else>
      <UFormField :label="$t('project.label.name')" :error="taken" required>
        <UInput v-model="form.label" class="w-full" :maxlength="60" />
      </UFormField>
      <UFormField :label="$t('project.label.icon')">
        <ChoiceSelect v-model="form.icon" :items="iconItems" :ui="PICKER_LIST" value-key="value" class="w-full" :leading-icon="form.icon" :aria-label="$t('project.label.icon')" />
      </UFormField>
      <div class="grid gap-4 sm:grid-cols-2">
        <UFormField :label="$t('project.setting.model')" :help="unreadHelp" :ui="FIELD_HELP" required>
          <ChoiceSelect
            :model-value="form.model === null ? undefined : keyOf(form.model)"
            :items="modelItems"
            :ui="PICKER_LIST"
            value-key="value"
            class="w-full"
            :aria-label="$t('project.setting.model')"
            @update:model-value="(key: string) => takeModel(choiceOf(key))"
          />
        </UFormField>
        <UFormField :label="$t('project.setting.effort')">
          <ChoiceSelect
            :model-value="form.effort ?? undefined"
            :items="effortItems"
            :ui="PICKER_LIST"
            value-key="value"
            class="w-full"
            :disabled="effortItems.length === 0"
            v-bind="{ clear: form.effort !== null } as object"
            :aria-label="$t('project.setting.effort')"
            @update:model-value="(effort: string | null) => form && (form.effort = effort ?? null)"
          />
        </UFormField>
      </div>
      <UFormField :label="$t('project.label.persona')">
        <GrowingTextarea v-model="form.persona" class="w-full" :rows="3" />
      </UFormField>

      <div v-for="group in groups" :key="group.kind" role="group" :aria-label="group.title" class="flex flex-col gap-2">
        <span class="text-sm font-medium text-default">{{ group.title }}</span>
        <p v-if="group.rows.length === 0" class="py-2 text-center text-sm text-muted">{{ group.empty }}</p>
        <USwitch
          v-for="row in group.rows"
          :key="row.key"
          color="neutral"
          :model-value="row.on"
          :label="row.label"
          :description="row.builtIn ? $t('project.status.built_in') : undefined"
          :disabled="row.locked"
          :ui="SWITCH_WORDS"
          :data-extension="group.kind"
          @update:model-value="row.turn"
        />
        <p v-if="group.rows.some((row) => row.locked)" class="text-sm text-muted" :class="PROSE">{{ $t("project.hint.maker_adds") }}</p>
      </div>

      <USwitch v-if="props.name !== null" v-model="form.liveOn" color="neutral" :label="$t('project.label.live_talk')" />
    </template>

    <template #footer>
      <UButton :label="props.name === null ? $t('project.action.make') : $t('common.action.save')" :disabled="!savable" :loading="saving" @click="save" />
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
import { Refusal } from "bmo-ui/app/domain/relay-failure";

import { useProject } from "../../composables/useProject";
import { blankForm, changedFields, DEFAULT_ICON, formOfOwn, itemKey, listedItems, switchedItems, switchedTools, toolsOn } from "../../domain/own-supervisor";
import { PICKER_LIST } from "../../domain/pickers";
import { FIELD_HELP, PROSE } from "../../domain/prose";

import type { ModelChoice, OwnSupervisor, OwnSupervisorChoices } from "../../../shared/types";
import type { OwnSupervisorForm } from "../../domain/own-supervisor";

// The faces offered, each with the pack's word for it.
const ICONS = {
  face: DEFAULT_ICON,
  robot: "i-material-symbols-smart-toy-outline",
  brain: "i-material-symbols-psychology-outline",
  support: "i-material-symbols-support-agent",
  star: "i-material-symbols-star-outline",
  idea: "i-material-symbols-lightbulb-outline",
  tool: "i-material-symbols-build-outline",
  code: "i-material-symbols-code",
  pen: "i-material-symbols-edit-outline",
  search: "i-material-symbols-search",
  study: "i-material-symbols-school-outline",
  notice: "i-material-symbols-campaign-outline"
};
const SWITCH_WORDS = { wrapper: "min-w-0", label: "break-all" };
// The refusals whose pack words speak of a project or of its room settings.
const REFUSALS = { "not-found": "project.message.setting_gone", forbidden: "project.message.own_forbidden", "road-not-supplied": "project.message.own_road" };

// `name` is the supervisor changed, or null to make one; `label` heads the dialog until it is read.
const props = defineProps<{ project: string; name: string | null; label: string }>();

const open = defineModel<boolean>("open", { default: false });

const emit = defineEmits<{ saved: [] }>();

const { t } = useI18n();
const { api, failed, attempt } = useProject();

const read = ref<OwnSupervisor | null>(null);
const choices = ref<OwnSupervisorChoices | null>(null);
const form = ref<OwnSupervisorForm | null>(null);
// The values the form opened with.
const opened = ref<OwnSupervisorForm | null>(null);
const state = ref<"reading" | "failed">("reading");
const saving = ref(false);
const taken = ref<string | undefined>(undefined);
// Which opening a read answers, so a late answer for another one is let fall.
let opening = 0;

const change = computed(() => (opened.value === null || form.value === null ? {} : changedFields(opened.value, form.value)));
const dirty = computed(() => Object.keys(change.value).length > 0);
const savable = computed(() => {
  const held = form.value;
  if (held === null || held.label.trim() === "" || held.model === null || saving.value) return false;
  return props.name === null || dirty.value;
});

const keyOf = (choice: ModelChoice): string => JSON.stringify([choice.provider, choice.model]);
function choiceOf(key: string): ModelChoice {
  const [provider, model] = JSON.parse(key) as [string, string];
  return { provider, model };
}

const iconItems = computed(() => {
  const items = Object.entries(ICONS).map(([name, value]) => ({ value, label: t(`project.icon.${name}`), icon: value }));
  const held = opened.value?.icon;
  if (held !== undefined && !items.some((one) => one.value === held)) items.unshift({ value: held, label: held.replace("i-material-symbols-", ""), icon: held });
  return items;
});

// The models offered, the one it runs on kept among them where it is offered no more.
const modelItems = computed(() => {
  const offered = (choices.value?.providers ?? []).flatMap((held) => held.models.filter((model) => model.inService).map((model) => ({ provider: held.provider, model: model.id })));
  const set = opened.value?.model;
  if (set && !offered.some((one) => keyOf(one) === keyOf(set))) offered.unshift(set);
  return offered.map((choice) => ({ value: keyOf(choice), label: `${choice.provider} · ${choice.model}` }));
});

const unreadHelp = computed(() => {
  const unread = (choices.value?.providers ?? []).filter((held) => held.unread).map((held) => held.provider);
  return unread.length > 0 ? t("project.hint.unread_models", { providers: unread.join(", ") }) : undefined;
});

function effortsOf(choice: ModelChoice | null): string[] {
  const held = choices.value?.providers.find((one) => one.provider === choice?.provider)?.models.find((model) => model.id === choice?.model);
  return (held?.efforts ?? []).filter((effort): effort is string => effort !== null);
}

const effortItems = computed(() => effortsOf(form.value?.model ?? null).map((effort) => ({ value: effort, label: effort })));

function takeModel(choice: ModelChoice): void {
  if (form.value === null) return;
  form.value.model = choice;
  if (form.value.effort !== null && !effortsOf(choice).includes(form.value.effort)) form.value.effort = null;
}

const mayAdd = computed(() => read.value?.mayAdd ?? true);

// The switches of the skills, the MCP servers and the tool limit. One who may not add cannot switch on what was off
// as the form opened.
const groups = computed(() => {
  const held = form.value;
  const was = opened.value;
  const offered = choices.value;
  if (held === null || was === null || offered === null) return [];

  const extensions = (["skills", "mcp"] as const).map((kind) => {
    const on = new Set(held[kind].map(itemKey));
    const before = new Set(was[kind].map(itemKey));

    return {
      kind,
      title: t(`project.setting.${kind}`),
      empty: t(`project.message.no_${kind}`),
      rows: listedItems(offered[kind], was[kind], mayAdd.value).map((item) => ({
        key: itemKey(item),
        label: item.name,
        builtIn: item.builtIn,
        on: on.has(itemKey(item)),
        locked: !mayAdd.value && !before.has(itemKey(item)),
        turn: (next: boolean) => {
          held[kind] = switchedItems(held[kind], item, next);
        }
      }))
    };
  });

  const on = toolsOn(held.tools, offered.unlimited);
  const before = toolsOn(was.tools, offered.unlimited);
  const tools = {
    kind: "tools" as const,
    title: t("project.label.tool_limit"),
    empty: t("project.message.no_tools"),
    rows: [...new Set([...offered.capabilities, ...before])].map((capability) => ({
      key: capability,
      label: capability,
      builtIn: false,
      on: on.includes(capability),
      locked: !mayAdd.value && !before.includes(capability),
      turn: (next: boolean) => {
        held.tools = switchedTools(held.tools, offered.unlimited, capability, next);
      }
    }))
  };

  return [...extensions, tools];
});

async function load(): Promise<void> {
  const mine = ++opening;
  read.value = null;
  choices.value = null;
  form.value = null;
  opened.value = null;
  taken.value = undefined;
  state.value = "reading";
  const name = props.name;
  try {
    const [offered, held] = await Promise.all([api.ownSupervisorChoices(props.project), name === null ? null : api.ownSupervisor(props.project, name)]);
    if (mine !== opening) return;
    choices.value = offered;
    read.value = held;
    opened.value = held === null ? blankForm(offered) : formOfOwn(held);
    form.value = { ...opened.value };
  } catch (error) {
    if (mine !== opening) return;
    state.value = "failed";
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

watch(
  () => form.value?.label,
  () => (taken.value = undefined)
);

async function save(): Promise<void> {
  if (form.value === null) return;
  saving.value = true;
  const body = change.value;
  const name = props.name;
  const write = async (): Promise<void> => {
    try {
      if (name === null) await api.makeOwnSupervisor(props.project, body);
      else await api.changeOwnSupervisor(props.project, name, body);
    } catch (error) {
      if (error instanceof Refusal && error.code === "name-taken") taken.value = t("project.code.name-taken");
      throw error;
    }
  };
  if (await attempt(write, t("project.message.saved"), REFUSALS)) {
    open.value = false;
    emit("saved");
  }
  saving.value = false;
}
</script>
