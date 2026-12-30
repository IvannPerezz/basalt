<script setup lang="ts">
import { useRouter } from 'vue-router'

import { report } from '../errors'
import { commands } from '../ipc/bindings'

/** Text of a project. `html` must come from the core, which already removed what can do harm. */
defineProps<{
  html: string
  /** The whole description of a project, with the titles and lines of a page. */
  page?: boolean
}>()
const router = useRouter()

/** Nothing can navigate this window: projects open here and the rest in the browser. */
function follow(event: MouseEvent): void {
  const link = (event.target as Element).closest('a')
  if (!link) return
  event.preventDefault()
  const url = link.getAttribute('href')
  if (!url) return
  const own = /^https:\/\/(?:www\.)?modrinth\.com\/(?:mod|datapack|shader|resourcepack|project)\/([\w-]+)\/?$/.exec(url)
  if (own?.[1]) void router.push({ name: 'project', params: { source: 'modrinth', id: own[1] } })
  else commands.openPlace({ type: 'page', url }).catch(report)
}
</script>

<template>
  <!-- eslint-disable-next-line vue/no-v-html -- see `crates/content/src/markup.rs` -->
  <div class="rich" :class="{ page }" @click="follow" @auxclick.prevent="follow" v-html="html" />
</template>

<style scoped>
.rich {
  overflow-wrap: anywhere;
  user-select: text;
}
.rich :deep(> * + *) {
  margin-top: 0.8em;
}
.rich :deep(h1) {
  font-size: 1.5em;
}
.rich :deep(h2) {
  font-size: 1.3em;
}
.rich :deep(h3) {
  font-size: 1.12em;
}
.rich :deep(:is(h1, h2, h3)) {
  margin-top: 1.4em;
}
.page {
  line-height: 1.6;
}
.page :deep(h1) {
  font-size: 2em;
}
.page :deep(h2) {
  font-size: 1.6em;
}
.page :deep(h3) {
  font-size: 1.3em;
}
.page :deep(h4) {
  font-size: 1.1em;
}
.page :deep(:is(h1, h2)) {
  border-bottom: 1px solid var(--plain-line);
  padding-bottom: 0.35em;
}
.rich :deep(> :first-child) {
  margin-top: 0;
}
.rich :deep(:is(ul, ol)) {
  padding-left: 1.5em;
  list-style: disc;
}
.rich :deep(ol) {
  list-style: decimal;
}
.rich :deep(a) {
  color: var(--accent-text);
  text-decoration: underline;
  text-underline-offset: 2px;
}
.rich :deep(img) {
  display: inline-block;
  max-width: 100%;
  height: auto;
  border-radius: var(--r-area);
}
.rich :deep(img:not([src])) {
  display: none;
}
.rich :deep(:is(pre, code)) {
  border-radius: 6px;
  background: var(--plain);
  font-family: 'Cascadia Mono', Consolas, 'SF Mono', Menlo, monospace;
  font-size: 0.9em;
}
.rich :deep(code) {
  padding: 1px 5px;
}
.rich :deep(pre) {
  overflow-x: auto;
  padding: 12px;
}
.rich :deep(pre code) {
  padding: 0;
  background: none;
}
.rich :deep(blockquote) {
  border-left: 3px solid var(--plain-line);
  padding-left: 1em;
  color: var(--text-soft);
}
.rich :deep(table) {
  display: block;
  overflow-x: auto;
}
.rich :deep(:is(td, th)) {
  border: 1px solid var(--plain-line);
  padding: 5px 10px;
}
.rich :deep(hr) {
  border-color: var(--plain-line);
}
</style>
