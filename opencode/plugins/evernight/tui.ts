import { readFileSync } from "node:fs"
import { Plugin } from "@opencode/plugin/tui"
import { NativeImage, type OptimizedBuffer } from "@opentui/core"
import { frameCount, frameMs, height as frameHeight, unpack, width as frameWidth } from "./animation"
import { baseColor as background, blendBase, composition, crop, emptyRegions } from "./layout"

const artwork = new URL("../../../assets/evernight-concept.png", import.meta.url)
const animation = new URL("../../../assets/evernight-frames.bin", import.meta.url)

export default Plugin.define({
  id: "evernight.home",
  setup(context) {
    const renderer = context.renderer
    const options = context.options ?? {}
    if (options.enabled === false || !renderer.addPostProcessFn || !NativeImage?.decode) return
    const animate = options.animation !== false
    const auto = options.auto_layout !== false
    const fps = Number(options.fps)
    const interval = fps >= 1 && fps <= 12 ? 1000 / fps : frameMs
    const brightness = Math.max(10, Math.min(100, Number(options.brightness) || 100))
    let live = !!NativeImage.fromRgba
    let decode: ReturnType<typeof unpack> | undefined
    let source: NativeImage | undefined
    let tiles = new Map<string, NativeImage>()
    let samples: Uint8Array | undefined
    let size = ""
    let layout: ReturnType<typeof composition> | undefined
    let failed = false
    let focused = true
    let timer: ReturnType<typeof setTimeout> | undefined
    let typing = false
    let start: number | undefined
    let index = -1

    function pause() {
      clearTimeout(timer)
      timer = undefined
      typing = false
      start = undefined
    }

    function replace(next?: NativeImage) {
      const old = source
      source = next
      if (!old) return
      const previous = tiles
      tiles = new Map()
      void renderer.idle().then(() => {
        previous.forEach(tile => tile.dispose())
        old.dispose()
      })
    }

    function hide() {
      pause()
      replace()
      samples = undefined
      decode = undefined
      layout = undefined
      index = -1
    }

    function update(aspect: number, columns: number, resized: boolean) {
      if (typing && source && !resized) return source
      if (live && ((focused && animate) || !source || resized)) {
        try {
          decode ??= unpack(readFileSync(animation), brightness)
          start ??= performance.now() - Math.max(index, 0) * frameMs
          const elapsed = performance.now() - start
          const tick = Math.floor(elapsed / interval)
          const next = animate ? Math.round(tick * interval / frameMs) % frameCount : 0
          if (next !== index || resized || !source) {
            if (auto && (!layout || resized)) layout = composition(frameWidth, frameHeight, aspect, columns)
            const pixels = decode(next)
            const image = layout
              ? NativeImage.fromRgba(layout.map(pixels), layout.width, layout.height)
              : NativeImage.fromRgba(pixels, frameWidth, frameHeight)
            if (options.pixel_perfect === false) {
              try {
                replace(image.resize({ width: Math.max(1, Math.round(image.width * 0.8)), kernel: "area" }))
              } finally {
                image.dispose()
              }
            } else replace(image)
            index = next
          }
          if (animate && focused && !timer) {
            timer = setTimeout(() => {
              timer = undefined
              renderer.requestRender()
            }, Math.ceil(interval - (performance.now() - start) % interval))
          }
        } catch (error) {
          live = false
          hide()
          console.warn("Evernight: using static artwork", error)
        }
      }
      return source ??= NativeImage.decode(readFileSync(artwork))
    }

    function render(buffer: OptimizedBuffer) {
      if (failed) return
      try {
        const { width, height } = buffer
        const resolution = renderer.resolution
        if (!renderer.capabilities?.kitty_graphics || !resolution ||
            width < 80 || height < 24 || context.ui.router.current().type !== "home") return hide()
        const [r, g, b, a] = context.theme.background.base.buffer
        if (a !== 255 || ((r << 16) | (g << 8) | b) !== background) return hide()
        const regions = buffer.withBuffers(cells => emptyRegions(cells, background))
        const aspect = resolution.width / resolution.height
        if (!regions.length || !Number.isFinite(aspect) || aspect <= 0) return hide()

        const key = `${width}:${height}:${aspect}`
        const image = update(aspect, width, size !== key)
        const view = crop(image.width, image.height, aspect)
        if (!samples || size !== key) {
          const scene = image.extract(view)
          try {
            const grid = scene.resize({ width, height })
            try {
              samples = grid.raw().data
            } finally {
              grid.dispose()
            }
          } finally {
            scene.dispose()
          }
          size = key
        }
        const grid = samples
        buffer.withBuffers(cells => blendBase(cells, background, grid))
        // OpenTUI transmits the full source per placement even for a crop.
        // Keep one neighbouring pixel for Kitty's linear filtering at tile edges.
        const used = new Set<string>()
        for (const { x, y, width: w, height: h } of regions) {
          const left = Math.round(view.width * x / width)
          const top = Math.round(view.height * y / height)
          const sw = Math.round(view.width * (x + w) / width) - left
          const sh = Math.round(view.height * (y + h) / height) - top
          if (!sw || !sh) continue
          const sx = view.left + left, sy = view.top + top
          const dx = Number(sx > 0), dy = Number(sy > 0)
          const id = `${sx}:${sy}:${sw}:${sh}`
          used.add(id)
          let tile = tiles.get(id)
          if (!tile) {
            tile = image.extract({
              left: sx - dx, top: sy - dy,
              width: sw + dx + Number(sx + sw < image.width),
              height: sh + dy + Number(sy + sh < image.height),
            })
            tiles.set(id, tile)
          }
          buffer.drawImage(tile, x, y, w, h, tile.width, tile.height, dx, dy, sw, sh, "kitty")
        }
        for (const [id, tile] of tiles) {
          if (used.has(id)) continue
          tiles.delete(id)
          void renderer.idle().then(() => tile.dispose())
        }
      } catch (error) {
        failed = true
        hide()
        console.warn("Evernight: background disabled", error)
      }
    }

    const blur = () => {
      if (options.pause_on_blur !== false) { focused = false; pause() }
    }
    const focus = () => { focused = true; renderer.requestRender() }
    // Keep the current placements while editing. Give the prompt first use
    // of the terminal channel, especially during bursts of keystrokes.
    function onInput() {
      if (!animate || !live || !source || !focused) return
      pause()
      typing = true
      timer = setTimeout(() => {
        timer = undefined
        typing = false
        renderer.requestRender()
      }, 600)
    }
    renderer.keyInput?.on("keypress", onInput)
    renderer.keyInput?.on("paste", onInput)
    renderer.on?.("blur", blur)
    renderer.on?.("focus", focus)
    renderer.addPostProcessFn(render)
    renderer.requestRender()
    return async () => {
      pause()
      renderer.keyInput?.off("keypress", onInput)
      renderer.keyInput?.off("paste", onInput)
      renderer.off?.("blur", blur)
      renderer.off?.("focus", focus)
      renderer.removePostProcessFn(render)
      renderer.requestRender()
      await renderer.idle()
      tiles.forEach(tile => tile.dispose())
      source?.dispose()
    }
  },
})
