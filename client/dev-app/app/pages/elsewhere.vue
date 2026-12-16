<script setup lang="ts">
// The console loads another screen's page as its own chunk, so the page being left stays mounted while the new
// screen resolves; this page waits the same way.
await new Promise((resolve) => setTimeout(resolve, 200));
</script>

<template>
  <main class="p-4 text-sm">Another screen of the dev host.</main>
</template>
