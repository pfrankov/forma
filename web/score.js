import { pulseLanes } from './decisions.js'
// Bit zero is the downbeat. A step is read from the sequencer even when
// its sound is soft or masked by the tail of the preceding chord.
export function scoreGrid(root) {
  const labels = pulseLanes(0, 0, 0)
  const rows = [0, 1, 2, 4, 5, 6, 7, 8]
  const element = (parent, tag, text) => {
    const node = document.createElement(tag)
    if (text) node.textContent = text
    parent.append(node)
    return node
  }
  const axis = element(root, 'div')
  axis.className = 'score-axis'
  axis.setAttribute('aria-hidden', 'true')
  for (let beat = 1; beat <= 4; beat++) element(axis, 'span', beat)
  const addLane = (name) => {
    const row = element(root, 'div')
    row.className = 'score-row'
    row.setAttribute('role', 'listitem')
    element(row, 'span', name)
    return Array.from({length: 16}, () => element(row, 'i'))
  }
  const lanes = labels.map(addLane)
  let last
  return {
    fill(masks, grounds) {
      const parts = pulseLanes(grounds & 3, (grounds >> 2) & 3, (grounds >> 4) & 3)
      if (parts.length > lanes.length) {
        lanes.push(addLane(parts.at(-1)))
        if (last !== undefined) lanes.at(-1)[last].classList.add('current')
      } else if (parts.length < lanes.length) lanes.pop()[0].parentNode.remove()
      lanes.forEach((cells, i) => {
        cells[0].parentNode.firstChild.textContent = parts[i]
        const steps = []
        cells.forEach((cell, index) => {
          const hit = Boolean(masks[rows[i]] & (1 << index))
          const opened = i === 2 && Boolean(masks[3] & (1 << index))
          cell.classList.toggle('hit', hit)
          cell.classList.toggle('open', opened)
          if (hit) steps.push(index + 1)
        })
        const title = steps.length ? 'шаги ' + steps.join(', ') : 'пауза'
        cells[0].parentNode.setAttribute('aria-label', parts[i] + ', ' + title)
      })
    },
    cursor(step) {
      if (last === step) return
      for (const cells of lanes) {
        cells[last]?.classList.remove('current')
        cells[step]?.classList.add('current')
      }
      last = step
    },
  }
}

export function liveScore(player, movement) {
  const $ = (selector) => document.querySelector(selector)
  const panel = $('#score-panel')
  const grid = scoreGrid($('#score-lines'))
  const toggle = $('#sheet-play')
  const number = $('#bar-number')
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const pending = []
  let observing = false, frame = 0, lastStep
  const visible = () => panel.matches(':popover-open') && !document.hidden
  const moves = () => movement() && !reduced.matches

  function apply(data) {
    if (data.rows) {
      grid.fill(data.rows, data.grounds)
      number.textContent = 'Такт ' + data.bar
      $('#score-music').hidden = false
      $('#score-invite').hidden = true
    }
    lastStep = data.step
    grid.cursor(moves() ? lastStep : undefined)
  }
  function flush(now) {
    frame = 0
    if (!observing || !visible()) return
    const at = player.outputTime(now)
    while (pending.length && pending[0].at <= at) apply(pending.shift())
    if (pending.length) frame = requestAnimationFrame(flush)
  }
  function receive(data) {
    if (!observing || !visible()) return
    if (data.at < 0 || player.state === 'paused' || !moves()) {
      apply(data)
      return
    }
    if (pending.length >= 16) pending.shift()
    pending.push(data)
    if (!frame) frame = requestAnimationFrame(flush)
  }
  function clear() {
    lastStep = undefined
    number.textContent = ''
    $('#score-music').hidden = true
    $('#score-invite').hidden = false
    grid.cursor(undefined)
  }
  function refresh() {
    const state = player.state
    const busy = state === 'starting' || state === 'pausing'
    const active = state === 'running' || state === 'pausing'
    const watch = visible() && (active || state === 'paused')
    if (watch !== observing) {
      observing = watch
      player.send('sheet', watch)
    }
    if (!observing || state === 'paused') {
      cancelAnimationFrame(frame)
      frame = 0
      if (observing) for (const data of pending) apply(data)
      pending.length = 0
    }
    if (state === 'idle') clear()
    if (!visible()) return
    toggle.disabled = busy
    toggle.querySelector('span').textContent =
      active ? 'Пауза' : state === 'paused' ? 'Продолжить' : 'Воспроизвести'
    toggle.querySelector('use').setAttribute('href', active ? '#pause' : '#play')
    grid.cursor(moves() ? lastStep : undefined)
    if (!$('#score-invite').hidden)
      $('#score-invite').textContent = state === 'idle'
        ? 'Включите музыку, чтобы увидеть, как партии складываются в общий ритм.'
        : 'Партитура появится на первой доле нового такта.'
  }
  panel.addEventListener('toggle', refresh)
  reduced.addEventListener('change', refresh)
  return {
    refresh, receive,
    reset() {
      if (panel.matches(':popover-open')) panel.hidePopover()
      clear()
      refresh()
    },
  }
}
