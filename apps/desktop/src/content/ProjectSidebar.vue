<script setup lang="ts">
import {
  Bug,
  CalendarPlus,
  Code,
  Crown,
  ExternalLink,
  Globe,
  HandCoins,
  Monitor,
  MonitorSmartphone,
  RefreshCw,
  Scale,
  Server,
  User,
} from '@lucide/vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { report } from '../errors'
import { useFormat } from '../format'
import { commands, type ContentProject, type Environment, type GameVersion, type LinkKind } from '../ipc/bindings'
import CategoryPill from './CategoryPill.vue'
import DiscordIcon from './DiscordIcon.vue'
import { gameFamilies } from './games'
import { isLoader } from './kinds'
import LoaderPill from './LoaderPill.vue'
import { platformsOf } from './platforms'

/** Beside the text of a project: where it works, who makes it and since when. */
const { project } = defineProps<{ project: ContentProject }>()
const { t } = useI18n()
const { since, date } = useFormat()

const known = ref<GameVersion[]>()
commands.gameVersions().then(
  (all) => (known.value = all),
  (error: unknown) => {
    console.warn(error)
    known.value = []
  },
)
const games = computed(() => (known.value ? gameFamilies(project.games, known.value) : []))
const platforms = computed(() => platformsOf(project.loaders))
/** A pack of resources is always for the client, so saying it helps nobody. */
const environments = computed(() =>
  project.kinds.some((kind) => kind === 'mod' || kind === 'modpack') ? project.environments : [],
)
const categories = computed(() => project.categories.filter((name) => !isLoader(name)))

const places = {
  client: Monitor,
  server: Server,
  both: MonitorSmartphone,
  singleplayer: User,
} satisfies Record<Environment, unknown>
const icons = {
  page: Globe,
  issues: Bug,
  source: Code,
  wiki: ExternalLink,
  discord: DiscordIcon,
  donate: HandCoins,
} satisfies Record<LinkKind, unknown>
const visit = (url: string) => commands.openPlace({ type: 'page', url }).catch(report)
const exact = (when: string) => date.value(Date.parse(when) / 1000)
</script>

<template>
  <aside class="grid grid-cols-1 content-start gap-3" :aria-label="t('project.details')">
    <section class="card">
      <h2>{{ t('project.compatibility') }}</h2>
      <template v-if="project.games.length">
        <h3>Minecraft: Java Edition</h3>
        <ul class="pills">
          <li v-for="game in games" :key="game" class="plain">{{ game }}</li>
        </ul>
      </template>
      <template v-if="platforms.length">
        <h3>{{ t('project.platforms') }}</h3>
        <ul class="pills">
          <li v-for="one in platforms" :key="one.name"><LoaderPill :platform="one" /></li>
        </ul>
      </template>
      <template v-if="environments.length">
        <h3>{{ t('project.environments') }}</h3>
        <ul class="pills">
          <li v-for="one in environments" :key="one" class="plain">
            <component :is="places[one]" :size="13" aria-hidden="true" /> {{ t(`project.environment.${one}`) }}
          </li>
        </ul>
      </template>
    </section>

    <section v-if="project.links.length" class="card">
      <h2>{{ t('project.links') }}</h2>
      <ul class="-mx-2 grid grid-cols-1">
        <li v-for="link in project.links" :key="link.url">
          <button type="button" class="link" :title="link.url" @click="visit(link.url)">
            <component :is="icons[link.kind]" :size="16" aria-hidden="true" />
            <span class="truncate">{{ t(`project.link.${link.kind}`) }}</span>
          </button>
        </li>
      </ul>
    </section>

    <section v-if="categories.length" class="card">
      <h2>{{ t('category.categories') }}</h2>
      <ul class="pills">
        <li v-for="one in categories" :key="one"><CategoryPill :name="one" /></li>
      </ul>
    </section>

    <section v-if="project.authors.length" class="card">
      <h2>{{ t('project.authors') }}</h2>
      <ul class="grid grid-cols-1 gap-2.5">
        <li v-for="author in project.authors" :key="author.name" class="flex items-center gap-2.5">
          <span class="face" aria-hidden="true">
            {{ author.name.charAt(0).toUpperCase() }}
            <img v-if="author.picture" :src="author.picture" alt="" loading="lazy" draggable="false" @error="($event.target as HTMLElement).remove()">
          </span>
          <span class="min-w-0">
            <span class="flex items-center gap-1.5 font-semibold text-strong">
              <span class="truncate">{{ author.name }}</span>
              <Crown v-if="author.owner" :size="14" class="flex-none text-accent-text" aria-hidden="true" />
            </span>
            <span v-if="author.role" class="block truncate text-xs text-soft">
              {{ author.owner ? t('project.owner') : author.role }}
            </span>
          </span>
        </li>
      </ul>
    </section>

    <section class="card">
      <h2>{{ t('project.details') }}</h2>
      <ul class="grid grid-cols-1 gap-2">
        <li v-if="project.license.name" class="detail">
          <Scale :size="16" aria-hidden="true" />
          <span class="min-w-0">
            {{ t('project.license') }}:
            <button v-if="project.license.url" type="button" class="license" :title="project.license.url" @click="visit(project.license.url)">
              {{ project.license.name }}
            </button>
            <template v-else>{{ project.license.name }}</template>
          </span>
        </li>
        <li v-if="project.published" class="detail" :title="exact(project.published)">
          <CalendarPlus :size="16" aria-hidden="true" /> {{ t('project.published', { ago: since(project.published) }) }}
        </li>
        <li v-if="project.updated" class="detail" :title="exact(project.updated)">
          <RefreshCw :size="16" aria-hidden="true" /> {{ t('project.updated', { ago: since(project.updated) }) }}
        </li>
      </ul>
    </section>
  </aside>
</template>

<style scoped>
.card {
  border-radius: var(--r-card);
  padding: 14px 16px 16px;
  background: var(--surface-3);
}
h2 {
  margin-bottom: 8px;
  font-size: 15px;
}
h3 {
  margin: 12px 0 6px;
  color: var(--text-soft);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0;
}
h2 + h3 {
  margin-top: 0;
}
.pills {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}
.pills > li {
  display: inline-flex;
}
.plain {
  align-items: center;
  gap: 5px;
  border-radius: var(--r-pill);
  padding: 1px 8px;
  background: var(--plain);
  font-size: 12px;
  font-weight: 600;
}
.link {
  display: flex;
  width: 100%;
  height: 32px;
  align-items: center;
  gap: 9px;
  border-radius: var(--r-item);
  padding: 0 8px;
  font-weight: 600;
  text-align: left;
  transition:
    background-color 0.15s,
    color 0.15s;
}
.link:hover {
  background: var(--plain);
  color: var(--text-strong);
}
.face {
  position: relative;
  display: grid;
  width: 34px;
  height: 34px;
  flex: none;
  place-items: center;
  overflow: hidden;
  border-radius: 50%;
  background: var(--plain-hover);
  color: var(--text-strong);
  font-weight: 700;
}
.face img {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}
.detail {
  display: flex;
  align-items: flex-start;
  gap: 9px;
}
.detail svg {
  flex: none;
  margin-top: 2px;
}
.license {
  color: var(--accent-text);
  text-align: left;
  text-decoration: underline;
  text-underline-offset: 2px;
}
</style>
