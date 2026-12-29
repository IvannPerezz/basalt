<script setup lang="ts">
import { Check, ChevronDown, TriangleAlert } from '@lucide/vue'
import { computed, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'

import { commands, type Update } from '../ipc/bindings'
import { motionFeel, motionOf } from '../motion'
import CollapseBox from '../ui/CollapseBox.vue'
import ProjectIcon from './ProjectIcon.vue'
import RichText from './RichText.vue'
import { sourceOf } from './sources'
import { summary, versionStep } from './versionText'

/** The whole card is the checkbox. `order` is its place in the list, so they come in one by one. */
const { update, game, order } = defineProps<{ update: Update; game: string; order: number }>()
const chosen = defineModel<boolean>({ required: true })
const { t } = useI18n()

const card = useTemplateRef('card')
const mark = useTemplateRef('mark')
const reading = ref(false)
const step = computed(() => versionStep(update.from, update.number, game))
/** CurseForge only tells the changes of one version at a time. */
const changelog = ref(update.changelog)
const about = computed(() => summary(changelog.value ?? ''))

onMounted(() => {
  if (!changelog.value && sourceOf(update.version) === 'curseforge') {
    commands.projectVersion(update.version).then((one) => (changelog.value = one.changelog), console.warn)
  }
  if (mark.value) motionOf(mark.value).set({ scale: chosen.value ? 1 : 0, opacity: chosen.value ? 1 : 0 })
  if (!card.value) return
  const motion = motionOf(card.value)
  motion.set({ y: 14, opacity: 0 })
  // Later ones are out of sight.
  setTimeout(() => void motion.to({ y: 0, opacity: 1 }, 'pop'), Math.min(order, 8) * 35)
})
watch(chosen, (on) => {
  if (!mark.value) return
  const motion = motionOf(mark.value)
  void motion.to({ scale: on ? 1 : 0 }, on ? 'bouncy' : 'exit')
  void motion.to({ opacity: on ? 1 : 0 }, 'exit')
})

function press(down: boolean): void {
  if (!card.value || (down && motionFeel() !== 'soft')) return
  void motionOf(card.value).to({ scale: down ? 0.985 : 1 }, down ? 'down' : 'press')
}
</script>

<template>
  <li ref="card" class="card" :class="{ chosen }">
    <button
      type="button"
      role="checkbox"
      class="cover"
      :aria-checked="chosen"
      :aria-label="`${update.project.title} ${update.number}`"
      @pointerdown.left="press(true)"
      @pointerup="press(false)"
      @pointerleave="press(false)"
      @pointercancel="press(false)"
      @click="chosen = !chosen"
    />
    <div class="flex items-center gap-3">
      <span class="box" aria-hidden="true"><span ref="mark" class="mark"><Check :size="14" :stroke-width="3.5" /></span></span>
      <ProjectIcon :url="update.project.icon_url" :size="42" />
      <div class="min-w-0 flex-1">
        <div class="flex items-baseline justify-between gap-3">
          <h3 class="truncate text-[15px]">{{ update.project.title }}</h3>
          <p class="flex-none text-xs text-soft tabular-nums" :title="`${update.from} → ${update.number}`">
            {{ step[0] }} → <strong class="text-(--good-text)">{{ step[1] }}</strong>
          </p>
        </div>
        <p v-if="update.world" class="truncate text-xs text-soft">{{ update.world }}</p>
        <p v-if="about" class="about" :class="{ faded: reading }">{{ about }}</p>
      </div>
      <button
        v-if="changelog"
        type="button"
        class="more"
        :aria-expanded="reading"
        :aria-label="t('content.see_changes')"
        :title="t('content.see_changes')"
        @click="reading = !reading"
      >
        <ChevronDown :size="18" class="arrow" :class="{ open: reading }" />
      </button>
    </div>
    <p v-if="update.held_by" class="mt-2 flex gap-2 text-(--warn-text)">
      <TriangleAlert :size="16" class="mt-0.5 flex-none" /> {{ t('content.held', { name: update.held_by }) }}
    </p>
    <CollapseBox :open="reading">
      <RichText class="changes" :html="changelog ?? ''" />
    </CollapseBox>
  </li>
</template>

<style scoped>
.card {
  position: relative;
  border-radius: var(--r-card);
  padding: 12px 14px;
  background: var(--plain);
  box-shadow: inset 0 0 0 1.5px transparent;
  transition:
    background-color 0.2s,
    box-shadow 0.2s;
}
.card:hover {
  background: var(--plain-hover);
}
.card.chosen {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  box-shadow: inset 0 0 0 1.5px var(--accent);
}
.cover {
  position: absolute;
  border-radius: inherit;
  inset: 0;
}
.box {
  display: grid;
  width: 22px;
  height: 22px;
  flex: none;
  place-items: center;
  border-radius: 50%;
  box-shadow: inset 0 0 0 2px var(--text-soft);
}
:global([data-design='basalt'] .card .box),
:global([data-design='basalt'] .card .mark) {
  border-radius: 5px;
}
.mark {
  display: grid;
  width: 100%;
  height: 100%;
  place-items: center;
  border-radius: 50%;
  background: var(--accent);
  color: var(--on-accent);
}
.about {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  font-size: 13px;
  transition: opacity 0.2s;
}
.about.faded {
  opacity: 0.45;
}
.more {
  position: relative;
  display: grid;
  width: 32px;
  height: 32px;
  flex: none;
  place-items: center;
  border-radius: var(--r-pill);
}
.more:hover {
  background: var(--plain-hover);
  color: var(--text-strong);
}
.arrow {
  transition: transform 0.25s;
}
.arrow.open {
  transform: rotate(180deg);
}
.changes {
  position: relative;
  max-height: 260px;
  overflow-y: auto;
  padding: 12px 4px 2px 34px;
}
</style>
