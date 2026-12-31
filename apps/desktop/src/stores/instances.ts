import { defineStore } from 'pinia'
import { computed, reactive, ref } from 'vue'

import { errorCode, errorText, report } from '../errors'
import { i18n } from '../i18n'
import { commands, events, type InstanceView, type NewInstance, type PlayTarget } from '../ipc/bindings'
import type { PlayState } from '../ui/PlayButton.vue'
import { inFront } from '../window'
import { useAccounts } from './accounts'

export function playState({ activity, installed }: InstanceView): PlayState {
  if (activity?.type === 'installing') return 'installing'
  if (activity?.type === 'starting') return 'starting'
  if (activity?.type === 'running') return 'running'
  return installed ? 'play' : 'install'
}

/** When it was last useful: played, or created if it never was. */
export const lastUsed = (instance: InstanceView) => instance.last_played ?? instance.created_at

export const useInstances = defineStore('instances', () => {
  const list = ref<InstanceView[]>([])
  const loaded = ref(false)
  const failure = ref<unknown>()
  /** From 0 to 1, by task. */
  const tasks = reactive(new Map<string, number>())

  const byId = (id: string) => list.value.find((instance) => instance.id === id)
  const recent = computed(() => [...list.value].sort((a, b) => lastUsed(b) - lastUsed(a)))
  const running = computed(() => list.value.filter((i) => i.activity?.type === 'running'))
  const busy = computed(() =>
    list.value.filter((i) => i.activity?.type === 'installing' || i.activity?.type === 'starting'),
  )
  const groups = computed(() =>
    [...new Set(list.value.flatMap((i) => i.group ?? []))].sort((a, b) => a.localeCompare(b)),
  )

  function progress({ activity }: InstanceView): number {
    return activity && 'task' in activity ? (tasks.get(activity.task) ?? 0) : 0
  }

  const taskProgress = (task: string) => tasks.get(task) ?? 0

  function put(instance: InstanceView): void {
    const index = list.value.findIndex(({ id }) => id === instance.id)
    if (index < 0) list.value.push(instance)
    else list.value[index] = instance
  }

  async function load(): Promise<void> {
    failure.value = undefined
    try {
      list.value = await commands.instances()
      loaded.value = true
    } catch (error) {
      failure.value = error
    }
  }

  /** For the user who is looking at something else. */
  async function tell(text: string): Promise<void> {
    try {
      if (!(await inFront())) await commands.tell(text)
    } catch (error) {
      console.warn(errorCode(error))
    }
  }
  function follow(instance: InstanceView): void {
    const before = byId(instance.id)?.activity?.type
    put(instance)
    const { t } = i18n.global
    const { name } = instance
    if (before === 'installing' && !instance.activity && instance.installed) void tell(t('notice.ready', { name }))
    if (before === 'running' && instance.crash) void tell(t('notice.crash', { name }))
  }

  async function start(): Promise<void> {
    await Promise.all([
      events.instanceUpdate.listen(({ payload }) => follow(payload)),
      events.instanceRemoved.listen(({ payload }) => {
        list.value = list.value.filter(({ id }) => id !== payload)
      }),
      events.instanceProblem.listen(({ payload }) => {
        report(payload.error)
        if (errorCode(payload.error) !== 'cancelled') void tell(errorText(payload.error))
      }),
      events.taskUpdate.listen(({ payload: { task_id, state } }) => {
        if (state.type === 'progress') tasks.set(task_id, state.total ? state.done / state.total : 0)
        else if (state.type !== 'started') tasks.delete(task_id)
      }),
    ])
    await load()
  }

  /** Runs something and shows its error. Returns whether it worked. */
  async function attempt(action: Promise<unknown>): Promise<boolean> {
    try {
      await action
      return true
    } catch (error) {
      report(error)
      return false
    }
  }

  const install = (id: string, repair = false) => attempt(commands.installInstance(id, repair))
  const stop = (id: string) => attempt(commands.stopInstance(id))

  /** Moves an instance to a group, or out of any. */
  async function setGroup(id: string, group: string | null): Promise<boolean> {
    const instance = byId(id)
    if (!instance) return false
    const { name, icon = null, options } = instance
    return attempt(commands.editInstance(id, { name, icon, group, options }))
  }

  /** Plays, after signing in if there is no account yet. A target is a world or a server. */
  async function play(id: string, target: PlayTarget | null = null): Promise<void> {
    try {
      await commands.playInstance(id, target)
    } catch (error) {
      if (errorCode(error) === 'no_account') useAccounts().askToSignIn(() => void play(id, target))
      else report(error)
    }
  }

  async function create(instance: NewInstance): Promise<InstanceView> {
    const created = await commands.createInstance(instance)
    put(created)
    return created
  }

  return {
    list,
    loaded,
    failure,
    recent,
    running,
    busy,
    groups,
    setGroup,
    byId,
    progress,
    taskProgress,
    load,
    start,
    attempt,
    install,
    stop,
    play,
    create,
  }
})
