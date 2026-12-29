import type { CrashCause, Dependency } from '../ipc/bindings'

type Translate = (key: string, values?: Record<string, unknown>) => string

/** What is wrong and what to do about it. */
export function explainCrash(cause: CrashCause, t: Translate): { text: string; items: string[] } {
  switch (cause.type) {
    case 'bad_argument':
      return cause.argument
        ? { text: t('crash.bad_argument_named', { argument: cause.argument }), items: [] }
        : { text: t('crash.bad_argument'), items: [] }
    case 'wrong_java':
      return cause.needed
        ? { text: t('crash.wrong_java_needed', { needed: cause.needed }), items: [] }
        : { text: t('crash.wrong_java'), items: [] }
    case 'dependencies':
      return { text: t('crash.dependencies'), items: cause.problems.map((p) => dependency(p, t)) }
    case 'duplicate_mod':
      return { text: t('crash.duplicate_mod', { id: cause.id }), items: [] }
    case 'wrong_loader':
      return { text: t('crash.wrong_loader'), items: cause.files }
    default:
      return { text: t(`crash.${cause.type}`), items: [] }
  }
}

function dependency({ by, needs, version, missing }: Dependency, t: Translate): string {
  const wanted = version ? `${needs} ${version}` : needs
  return t(missing ? 'crash.missing' : 'crash.incompatible', { by, needs: wanted })
}
