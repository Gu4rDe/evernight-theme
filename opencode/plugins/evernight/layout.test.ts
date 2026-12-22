import { expect, test } from "bun:test"
import type { BufferAccess } from "@opentui/core"
import { baseColor, blendBase, crop, emptyRegions } from "./layout"
import theme from "../../themes/evernight.json"

test("live background matches the installed theme", () => {
  expect(theme.dark.hue.gray[800].toLowerCase()).toBe(`#${baseColor.toString(16)}`)
})

const base = 0x0d0c11
function frame(width: number, height: number) {
  const size = width * height
  return {
    width, height,
    char: new Uint32Array(size).fill(32),
    attributes: new Uint32Array(size),
    bg: new Uint16Array(Array(size).fill([13, 12, 17, 255]).flat()),
  } as BufferAccess
}

test("merge adjacent rows and protect spaces between glyphs", () => {
  const cells = frame(6, 3)
  cells.char[1] = cells.char[4] = 65
  cells.attributes[7] = 1
  cells.bg[10 * 4] = 28
  expect(emptyRegions(cells, base)).toEqual([
    { x: 0, y: 0, width: 1, height: 2 },
    { x: 5, y: 0, width: 1, height: 2 },
    { x: 0, y: 2, width: 6, height: 1 },
  ])
})

test("draw between MCP status and version only in the footer", () => {
  const cells = frame(80, 24)
  for (const y of [10, 22]) {
    const row = y * 80
    cells.char.set(Array.from("2 MCP /mcps", c => c.charCodeAt(0)), row + 2)
    cells.char.fill(65, row + 73, row + 78)
  }
  const gaps = emptyRegions(cells, base).filter(r => r.x === 13)
  expect(gaps).toEqual([{ x: 13, y: 22, width: 60, height: 1 }])
})

test("tint only the base, preserving prompt, overlay and text", () => {
  const cells = frame(3, 1)
  cells.char[0] = 65
  cells.bg[4] = 30
  cells.bg[11] = 128
  blendBase(cells, base, new Uint8Array(12).fill(96))
  expect([...cells.bg]).toEqual([48,48,48,255, 30,12,17,255, 13,12,17,128])
  expect(cells.char[0]).toBe(65)
})

test("crop stays inside the scene and favours the right and bottom", () => {
  expect(crop(1920, 1080, 1)).toEqual({ left: 714, top: 0, width: 1080, height: 1080 })
  expect(crop(1920, 1080, 2)).toEqual({ left: 0, top: 84, width: 1920, height: 960 })
})
