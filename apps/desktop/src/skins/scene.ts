import type { SkinVariant } from '../ipc/bindings'
import type { Chip, Place } from './birth'
import { COLUMN_VERTICES, columnPicture, columnShape } from './column'
import { box, CAPE, move, multiply, parts, perspective, STRIDE, turnX, turnY, type Matrix, type PartName } from './model'
import { chipColors } from './stone'

const VERTEX = `
attribute vec3 position; attribute vec2 place; attribute vec3 normal; attribute vec4 limits;
uniform mat4 camera; uniform mat4 model;
varying vec2 spot; varying float light; varying vec4 area;
void main() {
  area = limits;
  vec4 at = model * vec4(position, 1.0);
  vec3 side = normalize(mat3(model) * normal);
  light = 0.66 + 0.34 * max(dot(side, normalize(vec3(-0.35, 0.7, 0.8))), 0.0);
  spot = place;
  gl_Position = camera * at;
}`
const FRAGMENT = `
precision mediump float;
uniform sampler2D skin; varying vec2 spot; varying float light; varying vec4 area;
void main() {
  vec4 color = texture2D(skin, clamp(spot, area.xy, area.zw));
  if (color.a < 0.02) discard;
  gl_FragColor = vec4(color.rgb * light * color.a, color.a);
}`

type Picture = HTMLImageElement | HTMLCanvasElement
export interface View {
  yaw: number
  pitch: number
  pose: (part: PartName) => Matrix
  /** Only while it leaves the stone. */
  place?: Place | undefined
  chips?: readonly Chip[] | undefined
  /** Stands on a column of basalt. */
  column?: boolean
}
/** A canvas with a player. Each one takes a part of the GPU, and there can only be a few. */
export interface Scene {
  shape: (variant: SkinVariant) => void
  paint: (target: 'skin' | 'cape', image: Picture | undefined) => void
  draw: (width: number, height: number, view: View) => void
  free: () => void
}

function compile(gl: WebGLRenderingContext): WebGLProgram | undefined {
  const program = gl.createProgram()
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, FRAGMENT],
  ] as const) {
    const shader = gl.createShader(type)
    if (!shader) return undefined
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  if (gl.getProgramParameter(program, gl.LINK_STATUS)) return program
  console.warn(gl.getProgramInfoLog(program))
  return undefined
}

function picture(gl: WebGLRenderingContext): WebGLTexture {
  const made = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, made)
  for (const name of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, name, gl.NEAREST)
  for (const name of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, name, gl.CLAMP_TO_EDGE)
  return made
}

export function createScene(canvas: HTMLCanvasElement): Scene | undefined {
  const gl = canvas.getContext('webgl', { alpha: true, antialias: true })
  const program = gl && compile(gl)
  if (!gl || !program) return undefined
  gl.useProgram(program)
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
  let offset = 0
  for (const [name, size] of [['position', 3], ['place', 2], ['normal', 3], ['limits', 4]] as const) {
    const at = gl.getAttribLocation(program, name)
    gl.enableVertexAttribArray(at)
    gl.vertexAttribPointer(at, size, gl.FLOAT, false, STRIDE * 4, offset * 4)
    offset += size
  }
  gl.enable(gl.DEPTH_TEST)
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  const camera = gl.getUniformLocation(program, 'camera')
  const model = gl.getUniformLocation(program, 'model')
  const pictures = { skin: picture(gl), cape: picture(gl) }
  const has = { skin: false, cape: false }
  let chipPicture: WebGLTexture | undefined
  let firstChip = 0
  let columnTexture: WebGLTexture | undefined
  let firstColumn = 0
  let shapes: { name: PartName; pivot: readonly [number, number, number]; first: number }[] = []

  return {
    shape(variant) {
      const data: number[] = []
      shapes = []
      const all = parts(variant)
      // What can be transparent goes last.
      for (const layer of ['inner', 'outer'] as const) {
        for (const part of layer === 'inner' ? [...all, CAPE] : all) {
          shapes.push({ name: part.name, pivot: part.pivot, first: data.length / STRIDE })
          data.push(...box(part, layer, part === CAPE ? [64, 32] : [64, 64]))
        }
      }
      firstChip = data.length / STRIDE
      for (const row of [0, 2]) {
        data.push(...box({ name: 'body', pivot: [0, 0, 0], corner: [-0.5, -0.5, -0.5], size: [1, 1, 1], inner: [0, row], grow: 0 }, 'inner', [4, 4]))
      }
      firstColumn = data.length / STRIDE
      data.push(...columnShape())
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(data), gl.STATIC_DRAW)
    },
    paint(target, image) {
      has[target] = image !== undefined
      if (!image) return
      gl.bindTexture(gl.TEXTURE_2D, pictures[target])
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
    },
    draw(width, height, { yaw, pitch, pose, place, chips, column = false }) {
      gl.viewport(0, 0, width, height)
      gl.clearColor(0, 0, 0, 0)
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
      if (!has.skin || !width || !height) return
      const ratio = width / height
      // Far enough for the player to fit also in a narrow place.
      const far = column ? 67 * Math.max(1, 0.76 / ratio) : 58 * Math.max(1, 0.62 / ratio)
      // With the column, the player leaves room under the feet.
      const view = multiply(move(0, column ? 3.6 : 0, -far), turnX(pitch + 0.08))
      gl.uniformMatrix4fv(camera, false, multiply(perspective(0.68, ratio, 1, 400), view))
      const floor = multiply(turnY(yaw), move(0, -16, 0))
      const player = place ? multiply(multiply(move(place.x, place.lift, 0), turnY(place.spin)), floor) : floor
      for (const { name, pivot, first } of shapes) {
        if (name === 'cape' && !has.cape) continue
        gl.bindTexture(gl.TEXTURE_2D, name === 'cape' ? pictures.cape : pictures.skin)
        gl.uniformMatrix4fv(model, false, multiply(multiply(player, move(...pivot)), pose(name)))
        gl.drawArrays(gl.TRIANGLES, first, 36)
      }
      if (column) {
        if (!columnTexture) {
          columnTexture = picture(gl)
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, columnPicture())
        }
        gl.bindTexture(gl.TEXTURE_2D, columnTexture)
        // The player starts a bit turned, and the column with a side to the front.
        gl.uniformMatrix4fv(model, false, multiply(floor, turnY(0.45)))
        // It fades, so its far sides would be seen through the near ones.
        gl.enable(gl.CULL_FACE)
        gl.drawArrays(gl.TRIANGLES, firstColumn, COLUMN_VERTICES)
        gl.disable(gl.CULL_FACE)
      }
      if (!chips?.length) return
      if (!chipPicture) {
        chipPicture = picture(gl)
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, chipColors())
      }
      gl.bindTexture(gl.TEXTURE_2D, chipPicture)
      for (const { hot, at } of chips) {
        gl.uniformMatrix4fv(model, false, multiply(floor, at))
        gl.drawArrays(gl.TRIANGLES, firstChip + (hot ? 36 : 0), 36)
      }
    },
    free() {
      gl.getExtension('WEBGL_lose_context')?.loseContext()
    },
  }
}
