<template>
  <!-- Entered words written in markdown, laid into the layer's `markdown` container: the layer styles its fenced
       blocks, and these classes its own words, lists, quotes and tables. -->
  <!-- eslint-disable-next-line vue/no-v-html -- the markup is the sanitised rendering of the markdown -->
  <div class="markdown min-w-0" :class="[PROSE, ELEMENTS]" v-html="html" />
</template>

<script setup lang="ts">
import { computed } from "vue";

import { markdownHtml } from "../../domain/markdown";
import { PROSE } from "../../domain/prose";

const props = defineProps<{ body: string }>();

const ELEMENTS = [
  "[&>*+*]:mt-3",
  "[&_:is(h1,h2,h3,h4,h5,h6)]:font-semibold [&_:is(h1,h2,h3,h4,h5,h6)]:text-highlighted [&_h1]:text-[1.2em] [&_h2]:text-[1.1em]",
  "[&_:is(ul,ol)]:ps-6 [&_ul]:list-disc [&_ol]:list-decimal",
  "[&_a]:text-primary [&_a]:underline [&_a:hover]:text-highlighted [&_a:active]:text-highlighted",
  "[&_blockquote]:border-s-4 [&_blockquote]:border-accented [&_blockquote]:ps-3 [&_blockquote]:text-muted",
  "[&_:not(pre)>code]:rounded-(--ui-radius) [&_:not(pre)>code]:bg-elevated [&_:not(pre)>code]:px-1",
  "[&_table]:block [&_table]:max-w-full [&_table]:overflow-x-auto [&_table]:border-collapse",
  "[&_:is(th,td)]:min-w-16 [&_:is(th,td)]:border [&_:is(th,td)]:border-default [&_:is(th,td)]:px-2 [&_:is(th,td)]:py-1 [&_:is(th,td)]:break-keep"
];

const html = computed(() => markdownHtml(props.body));
</script>
