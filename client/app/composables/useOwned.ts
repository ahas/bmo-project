import { ref, watch } from "vue";

// What a section reads of another service: read as it comes to stand and again as the project changes, its failure
// said in the section alone, the rest of the screen standing.
export function useOwned<T>(read: () => Promise<T>, stamp: () => number) {
  const list = ref<T | null>(null);
  const unread = ref(false);

  async function reread(): Promise<void> {
    try {
      list.value = await read();
      unread.value = false;
    } catch {
      unread.value = true;
    }
  }

  watch(stamp, () => void reread(), { immediate: true });

  return { list, unread, reread };
}
