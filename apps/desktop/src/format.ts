import { computed } from 'vue'
import { useI18n } from 'vue-i18n'

const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'] as const

export function formatBytes(bytes: number, locale: string): string {
  const step = bytes < 1 ? 0 : Math.min(Math.floor(Math.log2(bytes) / 10), UNITS.length - 1)
  const value = bytes / 1024 ** step
  return new Intl.NumberFormat(locale, {
    style: 'unit',
    unit: UNITS[step] ?? 'byte',
    maximumFractionDigits: step > 1 && value < 100 ? 1 : 0,
  }).format(value)
}

/** Hours and minutes. Less than a minute counts as zero minutes. */
export function formatDuration(seconds: number, locale: string): string {
  const total = Math.floor(seconds / 60)
  const [hours, minutes] = [Math.floor(total / 60), total % 60]
  const unit = (value: number, name: 'hour' | 'minute') =>
    new Intl.NumberFormat(locale, { style: 'unit', unit: name }).format(value)
  if (hours === 0) return unit(minutes, 'minute')
  return minutes === 0 ? unit(hours, 'hour') : `${unit(hours, 'hour')} ${unit(minutes, 'minute')}`
}

const AGO = [
  ['year', 31_536_000],
  ['month', 2_592_000],
  ['week', 604_800],
  ['day', 86_400],
  ['hour', 3600],
  ['minute', 60],
] as const

/** How long ago something was. Both times are in seconds. */
export function formatAgo(then: number, now: number, locale: string): string {
  const format = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' })
  const passed = Math.max(0, now - then)
  const [unit, size] = AGO.find(([, seconds]) => passed >= seconds) ?? ['second', 0]
  return size === 0 ? format.format(0, 'second') : format.format(-Math.floor(passed / size), unit)
}

export function useFormat() {
  const { locale } = useI18n()
  return {
    bytes: (value: number) => formatBytes(value, locale.value),
    duration: (seconds: number) => formatDuration(seconds, locale.value),
    /** 1.2 M */
    compact: (value: number) =>
      new Intl.NumberFormat(locale.value, { notation: 'compact', maximumFractionDigits: 1 }).format(value),
    /** From a date as text. */
    since: (then: string) => formatAgo(Date.parse(then) / 1000, Date.now() / 1000, locale.value),
    ago: (then: number) => formatAgo(then, Date.now() / 1000, locale.value),
    date: computed(() => {
      const format = new Intl.DateTimeFormat(locale.value, { dateStyle: 'medium', timeStyle: 'short' })
      return (seconds: number) => format.format(seconds * 1000)
    }),
  }
}
