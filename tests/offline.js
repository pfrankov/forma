// Run the production worklet with in-memory channel buffers. No audio device.
import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import { params, scenes } from '../web/profile.js'
const binary = readFileSync(
  new URL('../target/wasm32-unknown-unknown/release/forma_synth.wasm', import.meta.url),
)
const compileStart = performance.now()
const module = new WebAssembly.Module(binary)
export const compileMs = performance.now() - compileStart
const processor = readFileSync(new URL('../web/processor.js', import.meta.url), 'utf8')
export const profile = (i, sky = 0, habitat = -1) =>
  params(i, scenes[i].default, sky, null, scenes[i].instruments, habitat)
export function offline({
  rate = 48000,
  seed = 782357,
  mode = 0,
  volume = 1,
  dry = false,
  solo = null,
  seconds = 0,
  watch = false,
  report = () => {},
  settings = profile(mode),
} = {}) {
  let Processor
  class Mock {
    port = {
      postMessage: (data) => {
        this.last = data
        report(data)
      },
    }
  }
  const scope = {
    currentFrame: 0,
    AudioWorkletProcessor: Mock,
    registerProcessor: (_, cls) => (Processor = cls),
    sampleRate: rate,
    WebAssembly,
    Math,
    Float32Array,
  }
  runInNewContext(processor, scope)
  const start = performance.now()
  const node = new Processor({
    processorOptions: { module, seed, params: settings, volume, seconds, dry, solo, watch },
  })
  const initMs = performance.now() - start
  const left = new Float32Array(128),
    right = new Float32Array(128)
  const block = [[left, right]]
  return {
    node,
    initMs,
    left,
    right,
    rate,
    send: (type, value) => node.port.onmessage({ data: { type, value } }),
    run: () => {
      left.fill(0)
      right.fill(0)
      const running = node.process(null, block)
      scope.currentFrame += 128
      return running
    },
  }
}
