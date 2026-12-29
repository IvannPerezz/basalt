/** Velocity of the pointer over its last moments, in px/s. */
export function trackVelocity() {
  let points: { x: number; y: number; time: number }[] = []
  return {
    add(event: PointerEvent): void {
      points.push({ x: event.clientX, y: event.clientY, time: event.timeStamp })
      points = points.filter((point) => event.timeStamp - point.time < 100)
    },
    /** Zero if the pointer stopped before the release. */
    read(now: number): { x: number; y: number } {
      const first = points[0]
      const last = points.at(-1)
      if (!first || !last || now - last.time > 60 || last.time === first.time) return { x: 0, y: 0 }
      const seconds = (last.time - first.time) / 1000
      return { x: (last.x - first.x) / seconds, y: (last.y - first.y) / seconds }
    },
  }
}
