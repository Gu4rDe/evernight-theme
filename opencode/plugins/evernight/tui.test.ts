import { expect, mock, test } from "bun:test"
import { EventEmitter } from "node:events"

mock.module("@opencode/plugin/tui", () => ({ Plugin: { define: value => value } }))
const disposed: ReturnType<typeof mock>[] = []
function image({ width = 1920, height = 1080 } = {}) {
  const dispose = mock(() => {})
  disposed.push(dispose)
  return {
    width, height, dispose, extract: image, resize: image,
    raw: () => ({ data: new Uint8Array(80 * 24 * 4) }),
  }
}
mock.module("@opentui/core", () => ({ NativeImage: { decode: () => image(), fromRgba: () => image() } }))

test.each([false, true])("cache and dispose images, animation=%s", async animation => {
  disposed.length = 0
  const { default: plugin } = await import("./tui")
  let render
  let route = "home"
  const renderer = Object.assign(new EventEmitter(), {
    keyInput: new EventEmitter(),
    capabilities: { kitty_graphics: true },
    resolution: { width: 800, height: 480 },
    addPostProcessFn: fn => { render = fn },
    removePostProcessFn: mock(() => {}),
    requestRender: mock(() => {}),
    idle: async () => {},
  })
  const cleanup = await plugin.setup({
    renderer,
    options: { animation },
    ui: { router: { current: () => ({ type: route }) } },
    theme: { background: { base: { buffer: [16, 15, 20, 255] } } },
  })
  const buffer = {
    width: 80, height: 24, drawImage: mock(() => {}),
    withBuffers: fn => fn({
      width: 80, height: 24,
      char: new Uint32Array(1920).fill(32).fill(65, 80, 160),
      attributes: new Uint32Array(1920),
      bg: new Uint16Array(Array(1920).fill([16, 15, 20, 255]).flat()),
    }),
  }
  render(buffer)
  // The first text row splits the scene. The two placements include
  // neighbouring pixels but never draw into the protected row.
  const [upper, lower] = buffer.drawImage.mock.calls
  expect(upper.slice(1, 5)).toEqual([0, 0, 80, 1])
  expect(lower.slice(1, 5)).toEqual([0, 2, 80, 22])
  expect(upper[8]).toBe(0)
  expect(lower[8]).toBe(1)
  expect(upper[0].height).toBe(upper[10] + 1)
  expect(lower[0].height).toBe(lower[10] + 1)
  renderer.keyInput.emit("keypress")
  renderer.keyInput.emit("paste")
  renderer.emit("blur")
  const count = disposed.length
  render(buffer)
  expect(disposed.length).toBe(count)
  renderer.emit("focus")
  route = "session"
  render(buffer)
  await renderer.idle()
  expect(buffer.drawImage).toHaveBeenCalledTimes(4)
  expect(disposed[count - 1]).toHaveBeenCalledTimes(1)
  route = "home"
  render(buffer)
  await cleanup()
  expect(renderer.listenerCount("blur")).toBe(0)
  expect(renderer.listenerCount("focus")).toBe(0)
  expect(renderer.keyInput.listenerCount("keypress")).toBe(0)
  expect(renderer.keyInput.listenerCount("paste")).toBe(0)
  expect(renderer.removePostProcessFn).toHaveBeenCalledWith(render)
  for (const dispose of disposed) expect(dispose).toHaveBeenCalledTimes(1)
})
