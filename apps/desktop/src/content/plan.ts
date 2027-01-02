import type { InstallPlan } from '../ipc/bindings'

/** Whether a plan only adds finished files, so there is nothing that the user has to decide. */
export function onlyAdds(plan: InstallPlan | undefined): boolean {
  return Boolean(
    plan?.items.length &&
    !plan.problems.length &&
    plan.items.every((item) => !item.replaces && !item.manual && item.channel === 'release'),
  )
}
