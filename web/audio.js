// The first request can include the full sample bank over the network.
// Once the assets arrive, the worklet has its own, shorter deadline.
const downloadMs = 45000
const startupMs = 8000

// The inspector shares the compiled module. Only an explicit play gesture opens audio.
export class Player {
  state = 'idle'
  current = null
  compiled = null
  constructor(update, report, fail) {
    this.update = update
    this.report = report
    this.fail = fail
  }
  #state(name) {
    this.state = name
    this.update(name)
  }
  module() {
    if (!this.compiled) {
      // The browser instantiates the large PCM module asynchronously.
      // Only local start selection and wire metadata use this instance.
      // The worklet and the silent worker receive the shared compiled code.
      const url = new URL('./forma.wasm', import.meta.url)
      const response = fetch(url, { signal: AbortSignal.timeout(downloadMs) })
      const loading = WebAssembly.instantiateStreaming(response).catch((error) => {
        if (this.compiled === loading) this.compiled = null
        throw error
      })
      this.compiled = loading
    }
    return this.compiled
  }
  send(type, value) {
    this.current?.node?.port.postMessage({ type, value })
  }
  outputTime(now) {
    const ctx = this.current.context
    const stamp = ctx.getOutputTimestamp()
    // Both times refer to the same sample at the output. Account for
    // the part of a render quantum that has elapsed since the timestamp.
    return Math.min(
      ctx.currentTime,
      stamp.contextTime + Math.max(0, Math.min(0.05, (now - stamp.performanceTime) / 1000)),
    )
  }
  dispose() {
    const old = this.current
    this.current = null
    if (old) {
      clearTimeout(old.startup)
      old.context.onstatechange = null
      if (old.node) {
        old.node.port.onmessage = null
        old.node.onprocessorerror = null
        old.node.disconnect()
      }
      old.context.close().catch(() => {})
    }
    this.#state('idle')
  }
  #failed(session, error) {
    if (this.current !== session) return
    this.compiled = null
    console.error(error)
    this.dispose()
    this.fail('Звук остановился. Нажмите пуск, чтобы начать заново.')
  }
  async toggle(options) {
    if (this.state === 'starting' || this.state === 'pausing') return
    if (this.state === 'running') {
      this.#state('pausing')
      this.send('pause')
      return
    }
    this.#state('starting')
    let session = this.current
    try {
      if (session) {
        const resumed = session.context.resume()
        this.send('play')
        await resumed
        if (this.current === session) this.#state('running')
        return
      }
      if (
        !window.isSecureContext ||
        !window.AudioWorkletNode ||
        !window.AudioContext ||
        !window.WebAssembly
      ) {
        this.#state('idle')
        this.fail('Откройте «Форму» по HTTPS или на localhost в браузере с поддержкой Web Audio.')
        return
      }
      const context = new AudioContext({ latencyHint: 'playback' })
      session = this.current = { context }
      const timeout = () => this.#failed(session, new Error('Synth start timed out'))
      session.startup = setTimeout(timeout, downloadMs)
      const ready = context.resume()
      const [{ module, instance }] = await Promise.all([
        this.module(),
        ready,
        context.audioWorklet.addModule(new URL('./processor.js', import.meta.url)),
      ])
      if (session !== this.current) return
      clearTimeout(session.startup)
      session.startup = setTimeout(timeout, startupMs)
      const node = (session.node = new AudioWorkletNode(context, 'forma', {
        outputChannelCount: [2],
        numberOfInputs: 0,
        numberOfOutputs: 1,
        processorOptions: { module, ...options(instance) },
      }))
      node.onprocessorerror = () => this.#failed(session, new Error('Audio worklet stopped'))
      node.port.onmessage = ({ data }) => {
        if (session !== this.current) return
        if (data.type === 'ready') {
          clearTimeout(session.startup)
          this.#state('running')
          return
        }
        this.report(data)
        if (data.type === 'end') this.dispose()
        if (data.type === 'paused') {
          context
            .suspend()
            .then(() => {
              if (session === this.current) this.#state('paused')
            })
            .catch((error) => this.#failed(session, error))
        }
      }
      context.onstatechange = () => {
        if (this.current !== session) return
        if (context.state === 'closed') this.dispose()
        if (
          (context.state === 'interrupted' || context.state === 'suspended') &&
          this.state === 'running'
        )
          this.#state('paused')
        if (context.state === 'running' && this.state === 'paused') this.#state('running')
      }
      node.connect(context.destination)
    } catch (error) {
      this.#failed(session, error)
    }
  }
}
