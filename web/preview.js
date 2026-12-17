// No AudioContext, destination, playback or timers. Run the same engine
// for one requested bar at a time. No PCM leaves this worker.
import { scoreHorizon } from './trace.js'
let dsp, bar, rate
function publish(length) {
  const values = new Float32Array(
    dsp.memory.buffer,
    dsp.trace_snapshot(1),
    length * dsp.trace_stride(),
  ).slice()
  postMessage({ values, step: dsp.trace_position() & 15, rate }, [values.buffer])
}
self.onmessage = ({ data }) => {
  if (data.module) {
    dsp = new WebAssembly.Instance(data.module).exports
    const controls = new Float32Array(dsp.memory.buffer, dsp.parameters(), dsp.parameter_count())
    controls.set(data.params)
    rate = 48000
    dsp.init(rate, data.seed)
    dsp.trace_watch(+(data.params[0] !== 2))
    if (!dsp.trace_bar()) throw Error('Preview clock did not start')
    bar = 1
    publish(32)
    return
  }
  // No more than one bar of work per request. Even the slowest supported
  // mode fits within eight seconds of simulated music per bar.
  if (data.bar !== bar + 1 || data.bar > scoreHorizon) return
  if (!dsp.trace_bar()) throw Error('Preview clock did not advance')
  bar++
  publish(48)
}
