<script setup lang="ts">
import { Camera, Compass, House, Library, Plus, Server, Settings, Shirt } from '@lucide/vue'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

import InstanceIcon from '../instance/InstanceIcon.vue'
import InstanceMenu from '../instance/InstanceMenu.vue'
import { useInstances } from '../stores/instances'
import SlideMark from '../ui/SlideMark.vue'
import { openCreate, openSettings } from './dialogs'
import SideLink from './SideLink.vue'

const { t } = useI18n()
const instances = useInstances()

/** As many as fit: the links that are always there take 457 px, and each instance 48. */
const room = ref(5)
const measure = () => (room.value = Math.min(5, Math.max(0, Math.floor((window.innerHeight - 457) / 48))))
onMounted(() => {
  measure()
  window.addEventListener('resize', measure)
})
onUnmounted(() => window.removeEventListener('resize', measure))
const recent = computed(() => instances.recent.slice(0, room.value))
</script>

<template>
  <nav class="side" :aria-label="t('nav.main')">
    <SlideMark class="mark" />
    <SideLink :to="{ name: 'home' }" :label="t('nav.home')"><House /></SideLink>
    <SideLink :to="{ name: 'library' }" :label="t('nav.library')"><Library /></SideLink>
    <SideLink :to="{ name: 'discover' }" :label="t('nav.discover')"><Compass /></SideLink>
    <SideLink :to="{ name: 'skins' }" :label="t('nav.skins')"><Shirt /></SideLink>
    <SideLink :to="{ name: 'servers' }" :label="t('nav.servers')"><Server /></SideLink>
    <SideLink :to="{ name: 'screenshots' }" :label="t('nav.screenshots')"><Camera /></SideLink>
    <hr v-if="recent.length">
    <InstanceMenu v-for="instance in recent" :key="instance.id" v-slot="{ openAt }" :instance>
      <SideLink
        :to="{ name: 'instance', params: { id: instance.id } }"
        :label="instance.name"
        @contextmenu="openAt"
      >
        <InstanceIcon :instance :size="32" />
        <i v-if="instance.activity?.type === 'running'" class="live" />
      </SideLink>
    </InstanceMenu>
    <SideLink :label="t('nav.create')" @click="openCreate"><Plus /></SideLink>
    <SideLink class="mt-auto" :label="t('nav.settings')" @click="openSettings(undefined, $event)">
      <Settings />
    </SideLink>
  </nav>
</template>

<style scoped>
.side {
  position: relative;
  z-index: 20;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
  padding: 52px 0 12px;
}
.side .mark {
  border-radius: 14px;
  background: color-mix(in srgb, var(--accent) 20%, transparent);
}
hr {
  width: 28px;
  margin: 4px 0;
  border: 0;
  border-top: 1px solid var(--plain-line);
}
.live {
  position: absolute;
  right: 4px;
  bottom: 4px;
  width: 11px;
  height: 11px;
  border: 2px solid var(--surface-1);
  border-radius: 50%;
  background: var(--good-text);
}
</style>
