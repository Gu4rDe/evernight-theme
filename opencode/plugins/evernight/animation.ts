import { inflateRawSync } from "node:zlib"

export const frameMs = 80
export const frameCount = 100
export const width = 640, height = 360
const bytes = width * height

export function unpack(data: Buffer, brightness = 100) {
  if (data.toString("ascii", 0, 4) !== "EVN2") throw Error("Invalid Evernight animation")
  const palette = new Uint32Array(Uint8Array.from(data.subarray(4, 1028)).buffer)
  const channels = new Uint8Array(palette.buffer)
  if (brightness !== 100) {
    for (let i = 0; i < channels.length; i++) {
      if (i % 4 !== 3) channels[i] = Math.round(channels[i] * brightness / 100)
    }
  }
  let offset = 1028
  const frames = Array.from({ length: frameCount }, () => {
    const length = data.readUInt32LE(offset)
    offset += 4
    const frame = data.subarray(offset, offset + length)
    offset += length
    return frame
  })
  if (offset !== data.length) throw Error("Invalid frame lengths")
  function decode(index: number) {
    const pixels = inflateRawSync(frames[index], { maxOutputLength: bytes, chunkSize: bytes + 1 })
    if (pixels.length !== bytes) throw Error("Invalid frame size")
    return pixels
  }
  const base = decode(0)
  // One byte per pixel, at most 22 MiB for the entire loop. Reuse the RGBA
  // scratch space; the caller consumes it before requesting another frame.
  const cache = [base]
  const output = new Uint32Array(bytes)
  const rgba = new Uint8Array(output.buffer)
  return (index: number) => {
    if (!cache[index]) {
      const pixels = decode(index)
      for (let i = 0; i < bytes; i++) pixels[i] ^= base[i]
      cache[index] = pixels
    }
    const pixels = cache[index]
    for (let i = 0; i < bytes; i++) output[i] = palette[pixels[i]]
    return rgba
  }
}
