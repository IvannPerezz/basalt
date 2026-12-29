<script setup lang="ts">
import { Bug, Code, Download, ExternalLink, Globe, HandCoins, Heart, MessageCircle, PackageCheck, PackageX, Server } from '@lucide/vue'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'

import CategoryPill from '../content/CategoryPill.vue'
import { isKind, isLoader, kindOf, works } from '../content/kinds'
import ProjectIcon from '../content/ProjectIcon.vue'
import RichText from '../content/RichText.vue'
import VersionList from '../content/VersionList.vue'
import { errorText, report } from '../errors'
import { useFormat } from '../format'
import {
  commands,
  type ContentProject,
  type ContentVersion,
  type DependencyKind,
  type LinkKind,
  type Picture,
  type ProjectRef,
} from '../ipc/bindings'
import { isSoftware, runs } from '../servers/software'
import { openInstall, openPack, openPlugin } from '../shell/dialogs'
import { pageTitle } from '../shell/title'
import { useContent } from '../stores/content'
import { useInstances } from '../stores/instances'
import { useServers } from '../stores/servers'
import SkeletonBox from '../ui/SkeletonBox.vue'
import StateMessage from '../ui/StateMessage.vue'
import TabPanel from '../ui/TabPanel.vue'
import UiButton from '../ui/UiButton.vue'
import UiModal from '../ui/UiModal.vue'
import UiTabs from '../ui/UiTabs.vue'

const { id } = defineProps<{ source: string; id: string }>()
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const { compact, since } = useFormat()
const instances = useInstances()
const content = useContent()
const servers = useServers()

const project = ref<ContentProject>()
const versions = ref<ContentVersion[]>()
const failure = ref<unknown>()
const instance = computed(() => instances.byId(String(route.query.instance ?? '')))
const kinds = computed(() => (project.value?.kinds ?? []).filter(isKind))
const installed = computed(
  () => instance.value && project.value && content.installed(instance.value.id, project.value.id),
)

/** Where its plugins go, if it was opened from a server. */
const isPlugin = computed(() => project.value?.kinds.includes('plugin') ?? false)
const server = computed(() => servers.byId(String(route.query.server ?? '')))
const inServer = computed(
  () => server.value && project.value && servers.installed(server.value.id, project.value.id),
)
if (route.query.server && !servers.loaded) void servers.load()
watch(
  () => server.value?.id,
  (now) => {
    if (now && !servers.plugins.has(now)) servers.read(now).catch(console.warn)
  },
  { immediate: true },
)
const here = computed(() =>
  server.value ? { server: server.value.id } : instance.value ? { instance: instance.value.id } : {},
)

const categories = computed(() => (project.value?.categories ?? []).filter((name) => !isLoader(name)))

const isPack = computed(() => project.value?.kinds.includes('modpack') ?? false)
/** The instance of this modpack, if it was opened from it. */
const linked = computed(() =>
  isPack.value && instance.value?.pack?.project === project.value?.id ? instance.value : undefined,
)

const names = computed(() =>
  (['about', 'gallery', 'versions', 'dependencies'] as const).filter((name) => {
    if (name === 'gallery') return project.value?.gallery.length
    // Everything that a modpack needs is shown when it is opened.
    return name !== 'dependencies' || !isPack.value
  }),
)
type Tab = 'about' | 'gallery' | 'versions' | 'dependencies'
const tab = computed<Tab>({
  get: () => names.value.find((name) => name === route.query.tab) ?? 'about',
  set: (value) => void router.replace({ query: { ...route.query, tab: value } }),
})
const tabs = computed(() => names.value.map((value) => ({ value, label: t(`project.tab.${value}`) })))

async function load(): Promise<void> {
  failure.value = undefined
  try {
    project.value = await commands.project(id)
    pageTitle.value = project.value.title
    versions.value = await commands.projectVersions(project.value.id)
  } catch (error) {
    failure.value = error
  }
}
void load()
onBeforeUnmount(() => (pageTitle.value = ''))
watch(
  () => instance.value?.id,
  (now) => {
    if (now && !content.lists.has(now)) content.load(now).catch(console.warn)
  },
  { immediate: true },
)

/** The version whose dependencies are shown: the one that the instance would get, or the newest. */
const chosen = computed(() => {
  const target = instance.value
  const list = versions.value ?? []
  const own = server.value
  if (own) return list.find((one) => runs(one, own)) ?? list[0]
  return (target && list.find((one) => works(one, kindOf(one.loaders, kinds.value), target))) ?? list[0]
})
const known = ref(new Map<string, ProjectRef>())
watch([chosen, tab], async () => {
  const wanted = (chosen.value?.dependencies ?? []).flatMap((one) => one.project ?? [])
  if (tab.value !== 'dependencies' || !wanted.length || wanted.every((one) => known.value.has(one))) return
  try {
    const found = await commands.projectNames(wanted)
    known.value = new Map(found.map((one) => [one.id, one]))
  } catch (error) {
    report(error)
  }
})
const needs = computed(() =>
  (['required', 'optional', 'incompatible'] as const satisfies readonly DependencyKind[])
    .map((kind) => ({
      kind,
      items: (chosen.value?.dependencies ?? [])
        .filter((one) => one.kind === kind)
        .flatMap((one) => known.value.get(one.project ?? '') ?? []),
    }))
    .filter(({ items }) => items.length),
)

const icons = {
  page: Globe,
  issues: Bug,
  source: Code,
  wiki: ExternalLink,
  discord: MessageCircle,
  donate: HandCoins,
} satisfies Record<LinkKind, unknown>
const visit = (url: string) => commands.openPlace({ type: 'page', url }).catch(report)

const picture = ref<Picture>()
const zoomed = ref(false)
function zoom(one: Picture): void {
  picture.value = one
  zoomed.value = true
}

function installPlugin(version?: ContentVersion): void {
  if (!project.value) return
  const { id: project_id, title, icon_url = null } = project.value
  openPlugin({
    project: { id: project_id, title, icon_url },
    server: server.value?.id,
    ...(version && { version: version.id }),
  })
}
function installVersion(version: ContentVersion): void {
  // Some files are a mod and a plugin at once.
  const plugin = isPlugin.value && version.loaders.some(isSoftware)
  if (plugin && (server.value || !kindOf(version.loaders, kinds.value))) installPlugin(version)
  else install(version)
}

function install(version?: ContentVersion): void {
  if (!project.value) return
  const { id: project_id, title, icon_url = null } = project.value
  if (isPack.value) {
    openPack({
      project: { id: project_id, title, icon_url },
      ...(version && { version: version.id }),
      ...(linked.value && { instance: linked.value.id }),
    })
    return
  }
  const kind = version && kindOf(version.loaders, kinds.value)
  openInstall({
    project: { id: project_id, title, icon_url },
    kinds: kind ? [kind] : kinds.value,
    instance: instance.value?.id,
    ...(version && { version: version.id }),
    ...(installed.value?.world && { world: installed.value.world }),
  })
}
</script>

<template>
  <div class="mx-auto grid max-w-5xl content-start gap-5 p-6">
    <StateMessage v-if="failure" alert :icon="PackageX" :title="t('state.failed')" :text="errorText(failure)">
      <UiButton @click="load">{{ t('state.retry') }}</UiButton>
    </StateMessage>
    <template v-else-if="!project">
      <SkeletonBox class="h-24" />
      <SkeletonBox class="h-80" />
    </template>
    <template v-else>
      <header class="flex flex-wrap items-center gap-4">
        <ProjectIcon :url="project.icon_url" :size="84" />
        <div class="min-w-56 flex-1">
          <h1 class="text-2xl">{{ project.title }}</h1>
          <p class="mt-1 max-w-2xl">{{ project.description }}</p>
          <ul class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-soft">
            <li class="flex items-center gap-1.5" :title="t('discover.downloads')">
              <Download :size="15" /> {{ compact(project.downloads) }}
            </li>
            <li class="flex items-center gap-1.5" :title="t('discover.follows')">
              <Heart :size="15" /> {{ compact(project.follows) }}
            </li>
            <li>{{ t('project.updated', { ago: since(project.updated) }) }}</li>
          </ul>
        </div>
        <div class="grid justify-items-end gap-1.5">
          <UiButton v-if="kinds.length && !server" variant="primary" :disabled="Boolean(installed)" @click="install()">
            <Download /> {{ t(installed ? 'content.installed' : 'play.install') }}
          </UiButton>
          <UiButton v-else-if="isPack" variant="primary" @click="install()">
            <Download /> {{ t(linked ? 'content.update' : 'play.install') }}
          </UiButton>
          <p v-else-if="!isPlugin" class="max-w-52 text-right text-soft">{{ t('project.not_here') }}</p>
          <UiButton
            v-if="isPlugin"
            :variant="kinds.length && !server ? 'plain' : 'primary'"
            :disabled="Boolean(inServer)"
            @click="installPlugin()"
          >
            <Server /> {{ t(inServer ? 'content.installed' : 'plugins.install') }}
          </UiButton>
          <p v-if="server" class="text-xs text-soft">{{ server.name }}</p>
          <p v-if="instance && (kinds.length || linked)" class="text-xs text-soft">{{ instance.name }}</p>
        </div>
      </header>

      <dl class="flex flex-wrap gap-x-8 gap-y-3">
        <div v-if="project.authors.length">
          <dt class="text-xs font-bold text-soft">{{ t('project.authors') }}</dt>
          <dd class="text-strong">{{ project.authors.slice(0, 6).join(', ') }}</dd>
        </div>
        <div v-if="project.license.name">
          <dt class="text-xs font-bold text-soft">{{ t('project.license') }}</dt>
          <dd class="text-strong">{{ project.license.name }}</dd>
        </div>
        <div v-if="categories.length">
          <dt class="text-xs font-bold text-soft">{{ t('category.categories') }}</dt>
          <dd class="mt-0.5 flex flex-wrap gap-1.5"><CategoryPill v-for="one in categories" :key="one" :name="one" /></dd>
        </div>
      </dl>
      <ul v-if="project.links.length" class="flex flex-wrap gap-2">
        <li v-for="link in project.links" :key="link.url">
          <UiButton :title="link.url" @click="visit(link.url)">
            <component :is="icons[link.kind]" /> {{ t(`project.link.${link.kind}`) }}
          </UiButton>
        </li>
      </ul>

      <UiTabs v-model="tab" :options="tabs" :label="project.title" class="justify-self-start" />
      <TabPanel :index="names.indexOf(tab)">
        <RichText v-if="tab === 'about'" :html="project.body" />
        <ul v-else-if="tab === 'gallery'" class="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
          <li v-for="one in project.gallery" :key="one.url">
            <button type="button" class="picture" :aria-label="one.title ?? t('project.tab.gallery')" @click="zoom(one)">
              <img :src="one.url" :alt="one.description ?? ''" loading="lazy" draggable="false">
            </button>
            <p v-if="one.title" class="mt-1.5 truncate font-semibold text-strong">{{ one.title }}</p>
          </li>
        </ul>
        <template v-else-if="!versions"><SkeletonBox v-for="i in 5" :key="i" class="mb-2 h-14" /></template>
        <VersionList
          v-else-if="tab === 'versions'"
          :versions
          :kinds="project.kinds"
          :instance="isPack ? undefined : instance"
          :server
          :current="linked ? linked.pack?.version : (inServer ?? installed)?.version_id"
          @install="installVersion"
        />
        <div v-else class="grid gap-5">
          <p v-if="chosen" class="text-soft">{{ t('project.of_version', { version: chosen.number }) }}</p>
          <StateMessage
            v-if="!needs.length"
            :icon="PackageCheck"
            :title="t('project.no_dependencies')"
            :text="t('project.no_dependencies_help')"
          />
          <section v-for="group in needs" :key="group.kind">
            <h2 class="mb-2 text-base">{{ t(`project.needs.${group.kind}`) }}</h2>
            <ul class="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-2">
              <li v-for="one in group.items" :key="one.id">
                <RouterLink
                  class="need"
                  draggable="false"
                  :to="{ name: 'project', params: { source, id: one.id }, query: here }"
                >
                  <ProjectIcon :url="one.icon_url" :size="36" /> <span class="truncate">{{ one.title }}</span>
                </RouterLink>
              </li>
            </ul>
          </section>
        </div>
      </TabPanel>
      <UiModal v-model:open="zoomed" wide :title="picture?.title ?? project.title">
        <img v-if="picture" :src="picture.full_url" :alt="picture.description ?? ''" class="zoom">
        <p v-if="picture?.description" class="mt-3">{{ picture.description }}</p>
      </UiModal>
    </template>
  </div>
</template>

<style scoped>
.picture {
  display: block;
  width: 100%;
  aspect-ratio: 16 / 9;
  overflow: hidden;
  border-radius: var(--r-card);
  background: var(--surface-3);
}
.picture img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  transition: filter 0.15s;
}
.picture:hover img {
  filter: brightness(1.12);
}
.zoom {
  max-height: 68vh;
  margin: 0 auto;
  border-radius: var(--r-area);
}
.need {
  display: flex;
  align-items: center;
  gap: 10px;
  border-radius: var(--r-card);
  padding: 9px;
  background: var(--surface-3);
  color: var(--text-strong);
  font-weight: 600;
}
.need:hover {
  background: var(--surface-4);
}
</style>
