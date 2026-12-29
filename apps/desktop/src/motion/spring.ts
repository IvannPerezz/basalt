/** A spring described like Apple does: how much it bounces and how fast it gets there. */
export interface SpringConfig {
  /** 1 does not bounce; the lower, the more it does. */
  damping: number
  /** Seconds. Not a duration: a spring ends when it comes to rest. */
  response: number
}

export interface SpringState {
  value: number
  velocity: number
}

/** Constants of the equivalent physical spring with a mass of 1. */
export function physical({ damping, response }: SpringConfig) {
  return {
    stiffness: ((2 * Math.PI) / response) ** 2,
    damping: (4 * Math.PI * damping) / response,
  }
}

/** Exact position after `dt` seconds, so the result does not depend on the frame rate. */
export function advance(
  { value, velocity }: SpringState,
  target: number,
  config: SpringConfig,
  dt: number,
): SpringState {
  const omega = (2 * Math.PI) / config.response
  const zeta = Math.min(config.damping, 1)
  const offset = value - target
  const decay = Math.exp(-zeta * omega * dt)
  if (zeta === 1) {
    const b = velocity + omega * offset
    const position = offset + b * dt
    return { value: target + position * decay, velocity: (b - omega * position) * decay }
  }
  const damped = omega * Math.sqrt(1 - zeta * zeta)
  const b = (velocity + zeta * omega * offset) / damped
  const cos = Math.cos(damped * dt)
  const sin = Math.sin(damped * dt)
  const wave = offset * cos + b * sin
  return {
    value: target + wave * decay,
    velocity: (damped * (b * cos - offset * sin) - zeta * omega * wave) * decay,
  }
}

/** Where something thrown at `velocity` (px/s) would stop, relative to where it is. */
export function project(velocity: number, deceleration = 0.998): number {
  return ((velocity / 1000) * deceleration) / (1 - deceleration)
}

/** Resistance past a limit: the further, the less it follows. */
export function rubberband(overshoot: number, dimension: number): number {
  const c = 0.55
  return (overshoot * dimension * c) / (dimension + c * Math.abs(overshoot))
}

/** `value` inside the limits, or resisting beyond them. */
export function resist(value: number, min: number, max: number): number {
  if (value < min) return min + rubberband(value - min, max - min || 1)
  if (value > max) return max + rubberband(value - max, max - min || 1)
  return value
}
