import type { BufferAccess } from "@opentui/core"

export type Rect = { x: number; y: number; width: number; height: number }
export const baseColor = 0x100f14
const red = baseColor >> 16, green = (baseColor >> 8) & 255, blue = baseColor & 255

function isBase(bg: Uint16Array, k: number, background: number) {
  return bg[k + 3] === 255 && ((bg[k] << 16) | (bg[k + 1] << 8) | bg[k + 2]) === background
}

// Kitty placements cannot share cells with glyphs. Approximate the scene
// behind text with one colour per cell, keeping raised surfaces opaque.
export function blendBase(cells: BufferAccess, background: number, samples: Uint8Array) {
  const { bg, width, height } = cells
  for (let k = 0; k < width * height * 4; k += 4) {
    if (!isBase(bg, k, background)) continue
    const scale = Math.min(1, 48 / Math.max(1, samples[k], samples[k+1], samples[k+2]))
    for (let j = 0; j < 3; j++) bg[k+j] = Math.round(samples[k+j] * scale)
  }
}

// Protect text and spaces within labels. In the footer, the MCP status and
// version are separate labels with a long stretch of artwork between them.
export function emptyRegions(cells: BufferAccess, background: number): Rect[] {
  const { width, height, char, bg, attributes } = cells
  const result: Rect[] = []
  const previous = new Map<number, Rect>()
  function add(x: number, y: number, size: number) {
    if (size <= 0) return
    const last = previous.get(x)
    if (last && last.y + last.height === y && last.width === size) {
      last.height++
      return
    }
    const rect = { x, y, width: size, height: 1 }
    result.push(rect)
    previous.set(x, rect)
  }
  for (let y = 0; y < height; y++) {
    let left = width
    let right = -1
    for (let x = 0; x < width; x++) {
      const i = y * width + x
      const k = i * 4
      if (char[i] !== 32 || attributes[i] || !isBase(bg, k, background)) {
        if (y >= height - 2 && right >= 0 && x - right > 8) {
          add(right + 1, y, x - right - 1)
        }
        left = Math.min(left, x)
        right = x
      }
    }
    // A completely clear row is a single full-width image placement.
    if (right < 0) {
      add(0, y, width)
    } else {
      add(0, y, left)
      add(right + 1, y, width - right - 1)
    }
  }
  return result
}

// Only expand the empty middle of the landscape. Keep the moon and figure
// at their original aspect, and put the figure below the prompt on narrow screens.
export function composition(width: number, height: number, aspect: number, columns: number) {
  const compact = columns < 128 || aspect < 1.35
  const ratio = width / height
  const scale = compact ? Math.min(0.46, aspect / ratio) : Math.min(1, aspect / ratio)
  const sceneWidth = Math.round(width * Math.max(1, aspect / (ratio * scale)))
  const sceneHeight = Math.round(height / scale)
  const step = Math.max(sceneWidth / width, sceneHeight / height)
  const w = Math.max(1, Math.round(sceneWidth / step))
  const h = Math.max(1, Math.round(sceneHeight / step))
  const xs = new Uint32Array(w)
  const ys = new Uint32Array(h)
  const left = width * 0.34, right = width * 0.39
  for (let x = 0; x < w; x++) {
    const pos = x * step
    const middle = (pos - left) / (sceneWidth - left - right)
    xs[x] = pos < left ? pos : pos >= sceneWidth - right ? width - (sceneWidth - pos)
      : left + middle * (width - left - right)
  }
  const top = Math.floor(height * 0.30)
  const gap = sceneHeight - height
  const shade = new Uint8Array(h)
  for (let y = 0; y < h; y++) {
    const pos = y * step
    ys[y] = pos < top ? pos : pos >= top + gap ? pos - gap : top
    if (gap) {
      const fade = Math.min((pos - top) / (height * 0.06), (top + gap - pos) / (height * 0.08))
      shade[y] = Math.round(255 * Math.max(0, Math.min(1, fade + 1)))
    }
  }
  const output = new Uint32Array(w * h)
  return {
    width: w, height: h,
    map(rgba: Uint8Array) {
      const input = new Uint32Array(rgba.buffer, rgba.byteOffset, width * height)
      for (let y = 0; y < h; y++) {
        const from = ys[y] * width, to = y * w
        const alpha = shade[y]
        if (alpha === 255) {
          output.fill(0xff000000 | (blue << 16) | (green << 8) | red, to, to + w)
          continue
        }
        for (let x = 0; x < w; x++) {
          const pixel = input[from + xs[x]]
          if (!alpha) output[to + x] = pixel
          else {
            const mix = (value: number, base: number) => Math.round((value * (255-alpha) + base * alpha) / 255)
            output[to + x] = 0xff000000 | mix(pixel & 255, red) |
              (mix((pixel >> 8) & 255, green) << 8) | (mix((pixel >> 16) & 255, blue) << 16)
          }
        }
      }
      return new Uint8Array(output.buffer)
    },
  }
}

// Fallback for the static PNG.
export function crop(width: number, height: number, aspect: number) {
  const w = Math.min(width, Math.max(1, Math.round(height * aspect)))
  const h = Math.min(height, Math.max(1, Math.round(width / aspect)))
  return {
    left: Math.round((width - w) * 0.85),
    top: Math.round((height - h) * 0.7),
    width: w,
    height: h,
  }
}
