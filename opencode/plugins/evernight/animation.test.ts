import { expect, test } from "bun:test"
import { createHash } from "node:crypto"
import { readFileSync } from "node:fs"
import { frameCount, frameMs, height, unpack, width } from "./animation"
import { composition } from "./layout"

const packed = readFileSync(new URL("../../../assets/evernight-frames.bin", import.meta.url))

test("all 100 frames match the GIF sampled at the centre of each 3x3 block", () => {
  const get = unpack(packed)
  const hash = createHash("sha256")
  const first = get(0).slice()
  for (let i = 0; i < frameCount; i++) hash.update(get(i))
  expect(hash.digest("hex")).toBe("8cf6b4e172f4ab9b2fb5c3acefb74eefa42e84174a5c51893c0afaa01854c78d")
  expect(frameMs * frameCount).toBe(8000)
  expect(get(0)).toEqual(first)
  expect(() => unpack(packed.subarray(0, -1))).toThrow()
})

test("preserve original pixels at 16:9 and keep the two focal points in compact mode", () => {
  const frame = unpack(packed)(0)
  expect(composition(width, height, 16 / 9, 150).map(frame)).toEqual(frame)
  const compact = composition(width, height, 1, 90)
  const pixels = compact.map(frame)
  expect(compact.width).toBe(compact.height)
  const color = (x: number, y: number) => pixels[(Math.floor(y * compact.height) * compact.width + Math.floor(x * compact.width)) * 4]
  expect(color(0.13, 0.09)).toBeGreaterThan(50)
  expect(color(0.84, 0.76)).toBeGreaterThan(50)
  expect(color(0.5, 0.5)).toBe(16)
})
