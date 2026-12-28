import { computed, onBeforeUnmount, ref, watch } from "vue";

import type { Project } from "../../shared/types";

/** What is typed and picked for a project's name, description and picture and not yet saved. The settings window holds
 *  it, so it stands while another section is read and is asked about before the window closes. */
export function useIdentityDraft(project: () => Project) {
  const name = ref(project().name);
  const description = ref(project().description);
  const picked = ref<{ file: File; preview: string } | null>(null);
  // What the service last held, which the fields are compared with: ahead of the project's next read after a save.
  const held = ref({ name: project().name, description: project().description });
  const edited = computed(() => name.value !== held.value.name || description.value !== held.value.description);
  const dirty = computed(() => edited.value || picked.value !== null);

  function letGo(): void {
    if (picked.value !== null) URL.revokeObjectURL(picked.value.preview);
    picked.value = null;
  }

  function pick(file: File): void {
    letGo();
    picked.value = { file, preview: URL.createObjectURL(file) };
  }

  // A field nobody typed in takes the new value as the project changes.
  function follow(now: { name: string; description: string }): void {
    if (name.value === held.value.name) name.value = now.name;
    if (description.value === held.value.description) description.value = now.description;
    held.value = { name: now.name, description: now.description };
  }

  function saved(now: { name: string; description: string }): void {
    name.value = now.name;
    description.value = now.description;
    follow(now);
  }

  watch(
    () => [project().name, project().description] as const,
    ([nowName, nowDescription]) => follow({ name: nowName, description: nowDescription })
  );
  onBeforeUnmount(letGo);

  return { name, description, picked, edited, dirty, saved, pick, letGo };
}

export type IdentityDraft = ReturnType<typeof useIdentityDraft>;
