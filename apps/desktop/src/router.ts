import { createRouter, createWebHashHistory, type RouteRecordRaw } from 'vue-router'

const routes: RouteRecordRaw[] = [
  { path: '/', name: 'home', component: () => import('./views/HomeView.vue') },
  { path: '/library', name: 'library', component: () => import('./views/LibraryView.vue') },
  {
    path: '/instance/:id',
    name: 'instance',
    component: () => import('./views/InstanceView.vue'),
    props: true,
  },
  {
    path: '/discover/:kind?',
    name: 'discover',
    component: () => import('./views/DiscoverView.vue'),
    props: true,
  },
  {
    path: '/project/:source/:id',
    name: 'project',
    component: () => import('./views/ProjectView.vue'),
    props: true,
  },
  { path: '/skins', name: 'skins', component: () => import('./views/SkinsView.vue') },
  { path: '/servers', name: 'servers', component: () => import('./views/ServersView.vue') },
  { path: '/server/:id', name: 'server', component: () => import('./views/ServerView.vue'), props: true },
  { path: '/screenshots', name: 'screenshots', component: () => import('./views/ScreenshotsView.vue') },
  {
    path: '/settings/:section?',
    name: 'settings',
    component: () => import('./views/SettingsView.vue'),
    props: true,
  },
  { path: '/:rest(.*)', redirect: '/' },
]

// Not part of the released app.
if (import.meta.env.DEV) {
  routes.unshift({
    path: '/gallery',
    name: 'gallery',
    component: () => import('./gallery/GalleryView.vue'),
    meta: { bare: true },
  })
}

export const router = createRouter({ history: createWebHashHistory(), routes })
