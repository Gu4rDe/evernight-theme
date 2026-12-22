// Rebuild the offline animation with Node and FFmpeg. Each frame can be
// reconstructed independently, so slow displays can skip missed deadlines.
import { spawn } from "node:child_process"
import { writeFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { deflateRawSync } from "node:zlib"

const gif = fileURLToPath(new URL("../assets/evernight-living.gif", import.meta.url))
const output = new URL("../assets/evernight-frames.bin", import.meta.url)
const width = 640, height = 360
const ffmpeg = spawn("ffmpeg", [
  "-v", "error", "-i", gif,
  "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
], { stdio: ["ignore", "pipe", "inherit"] })
const done = new Promise(resolve => ffmpeg.on("close", resolve))
const frame = Buffer.alloc(width * height * 9 * 4)
const words = new Uint32Array(frame.buffer)
const palette = Buffer.alloc(256 * 4)
const colors = new Map()
const indexed = Buffer.alloc(width * height)
const chunks = [Buffer.from("EVN2"), palette]
let offset = 0, base
for await (const chunk of ffmpeg.stdout) {
  let start = 0
  while (start < chunk.length) {
    const n = chunk.copy(frame, offset, start)
    offset += n
    start += n
    if (offset < frame.length) continue
    // Sample the centre of each 3x3 block without colour conversion.
    for (let i = 0; i < indexed.length; i++) {
      const src = (Math.floor(i / width) * 3 + 1) * width * 3 + (i % width) * 3 + 1
      const color = words[src]
      if (!colors.has(color)) {
        if (colors.size === 256) throw Error("GIF uses more than 256 colors")
        frame.copy(palette, colors.size * 4, src * 4, src * 4 + 4)
        colors.set(color, colors.size)
      }
      indexed[i] = colors.get(color)
      if (base) indexed[i] ^= base[i]
    }
    base ??= Buffer.from(indexed)
    const packed = deflateRawSync(indexed, { level: 6 })
    const size = Buffer.alloc(4)
    size.writeUInt32LE(packed.length)
    chunks.push(size, packed)
    offset = 0
  }
}
if (await done !== 0 || offset || chunks.length !== 202) throw Error("Expected 100 complete frames")
writeFileSync(output, Buffer.concat(chunks))
