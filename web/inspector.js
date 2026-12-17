import {
  Timeline,
  scoreHorizon,
  traceReader,
  indexOf,
  atIndex,
  nextAttack,
  nextDecision,
  around,
  barStart,
} from './trace.js'
import { composition, landmark } from './composition.js'
import {
  advanceReason,
  explain,
  tone,
  lane,
  lanes,
  section,
  rangeOf,
  styles,
  grounds,
  pitch,
  lengths,
  primaryRow,
  origin,
  holding,
} from './decisions.js'
import { report, routing } from './inspect-report.js'
import { scenes } from './modes.js'

const $ = (id) => document.getElementById(id)
const number = (n) => String(n).padStart(2, '0')
const stamp = (s) => Math.floor(s / 60) + ':' + number(Math.floor(s % 60))
const masks = (bar) =>
  bar?.reduce((out, s) => {
    for (const n of s.notes) out[n.row] |= 1 << s.step
    return out
  }, Array(8).fill(0))

// A single roving tab stop for the score. Each cell is also a real button,
// including rests, so a suppressed note is as easy to study as a played one.
function score(root, choose) {
  const rows = []
  const make = (parent, tag, role, text) => {
    const e = document.createElement(tag)
    if (role) e.setAttribute('role', role)
    if (text) e.textContent = text
    parent.append(e)
    return e
  }
  // The whole bar stays visible. The four larger targets repeat the
  // selected beat for touch input, including silences and stacked notes.
  let cursor = 0,
    main = 0
  const detail = Array.from({ length: 4 }, (_, i) => {
    const cell = make($('beat-steps'), 'button')
    make(cell, 'span')
    make(cell, 'b')
    cell.onclick = () => choose(main, 4 * Math.floor(cursor / 4) + i)
    return cell
  })
  $('beat-back').onclick = () => choose(main, cursor - 4)
  $('beat-next').onclick = () => choose(main, cursor + 4)
  const axis = make(root, 'div', 'row')
  axis.className = 'inspect-axis'
  make(axis, 'span', 'columnheader', 'Шаг')
  const ticks = Array.from({ length: 16 }, (_, i) =>
    make(axis, 'span', 'columnheader', String(i + 1)),
  )
  for (let row = 0; row < 8; row++) {
    const line = make(root, 'div', 'row')
    line.className = 'inspect-lane'
    line.dataset.row = row
    const title = make(make(line, 'span', 'rowheader'), 'button')
    title.className = 'pick-lane'
    title.tabIndex = -1
    title.onclick = () => choose(row, cursor)
    const cells = Array.from({ length: 16 }, (_, step) => {
      const cell = make(line, 'button', 'gridcell')
      cell.tabIndex = -1
      cell.dataset.step = step
      const mark = make(cell, 'span')
      mark.setAttribute('aria-hidden', 'true')
      cell.onclick = () => choose(row, step)
      return cell
    })
    rows.push({ line, title, cells })
  }
  return (view, bar, selected, row, focus) => {
    const slots = view.bars.get(bar)
    const labels = lanes(slots[0])
    const current = !view.preview && bar === view.head.bar ? view.head.step : -1
    cursor = selected.bar === bar ? selected.step : Math.max(0, current)
    main = labels[row] ? row : primaryRow(slots[cursor])
    const start = cursor - (cursor % 4)
    $('beat-back').disabled = start === 0
    $('beat-next').disabled = start === 12
    $('beat-detail').setAttribute(
      'aria-label',
      lane(slots[cursor], main) + ', доля ' + (1 + start / 4),
    )
    for (const [i, cell] of detail.entries()) {
      const at = start + i
      const part = slots[at].notes.filter((n) => n.row === main)
      const held = part.length ? [] : holding(view, slots[at], main)
      const name = part.length
        ? part[0].note
          ? part.map((n) => pitch(n.note)).join(' ')
          : 'Удар'
        : main === 6 && slots[at].figure_return
          ? 'Эхо'
          : held.length
          ? 'Тянется'
          : 'Пауза'
      cell.setAttribute('aria-pressed', String(at === cursor))
      cell.setAttribute('aria-label', lane(slots[at], main) + ', шаг ' + (at + 1) + ', ' + name)
      cell.firstChild.textContent = at + 1
      cell.lastChild.textContent = name
    }
    for (const [i, tick] of ticks.entries()) {
      tick.className =
        i === current ? 'clock' : i === cursor && bar === selected.bar ? 'picked' : ''
    }
    for (let i = 0; i < rows.length; i++) {
      const { line, title, cells } = rows[i]
      line.hidden = !labels[i]
      if (line.hidden) continue
      if (title.textContent !== labels[i]) title.textContent = labels[i]
      line.classList.toggle('chosen-line', i === main && selected.bar === bar)
      for (const [t, cell] of cells.entries()) {
        const s = slots[t]
        const notes = s.notes.filter((n) => n.row === i)
        const holds = notes.length ? [] : holding(view, s, i)
        const selectedHere = i === row && t === selected.step && s.bar === selected.bar
        const mark = notes.length ? origin(view, s, i) : ''
        const echo = i === 6 && s.figure_return && !notes.length && !holds.length
        const state =
          echo ? 'echo' : mark === 'В плане'
            ? 'plan'
            : mark === 'Прогноз'
              ? 'forecast'
              : notes.length
                ? 'actual'
                : holds.length
                  ? 'held'
                  : 'rest'
        const pitches = notes.filter((n) => n.note).map((n) => pitch(n.note))
        const description = echo ? 'эхо ' + pitch(s.figure_pitch) + ' с шага ' + s.figure_origin : notes.length
          ? (pitches.length ? pitches.join(', ') : 'удар') + ', ' + mark
          : holds.length
            ? 'продолжение'
            : 'пауза'
        const note = notes[0] ?? holds[0]
        const sync = note?.across ? (notes.length ? 'start' : 'carry') : ''
        const label =
          lane(s, i) +
          ', шаг ' +
          (t + 1) +
          ', ' +
          description +
          (note?.units ? ', ' + lengths(notes.length ? notes : holds) : '') +
          (sync ? ', синкопа' : '')
        if (cell.title !== label) {
          cell.title = label
          cell.setAttribute('aria-label', label)
          cell.dataset.mark = state
          if (sync) cell.dataset.sync = sync
          else delete cell.dataset.sync
          const markNode = cell.firstChild
          markNode.replaceChildren()
          if (echo) markNode.textContent = '↝'
          if (pitches.length) {
            const key = notes[0].note
            make(markNode, 'em', null, tone(key))
            make(
              markNode,
              'small',
              null,
              String(Math.floor(key / 12) - 1) + (pitches.length > 1 ? '⁺' : ''),
            )
          }
        }
        cell.classList.toggle('clock', t === current)
        cell.classList.toggle('picked', t === cursor && selected.bar === bar)
        cell.classList.toggle('open-hat', i === 2 && notes[0]?.instrument === 24)
        if (cell.getAttribute('aria-selected') !== String(selectedHere))
          cell.setAttribute('aria-selected', String(selectedHere))
        cell.tabIndex = i === main && t === cursor ? 0 : -1
      }
    }
    if (focus) rows[main].cells[cursor].focus({ preventScroll: true })
  }
}

export function inspector(player, settings, play, updateMotion) {
  const panel = $('inspector')
  let firstStep,
    firstBar,
    openPath,
    scale = 'bar',
    mapBar,
    calculating
  const hints = $('inspect-keys').textContent
  function readLink() {
    const query = new URLSearchParams(location.search)
    firstStep = query.get('debug') === '1' ? Number(query.get('step')) : 0
    const barParam = Number(query.get('bar'))
    firstBar =
      query.get('debug') === '1' && Number.isInteger(barParam) && barParam > 1 && barParam <= scoreHorizon
        ? barParam
        : 1
    openPath = query.get('debug') === '1' && query.get('view') === 'tree'
    scale = query.get('debug') === '1' && query.get('view') === 'map' ? 'map' : 'bar'
  }
  readLink()
  let reader,
    loading,
    stream,
    session,
    worker,
    workerBusy = false,
    observing = false,
    serial = 0,
    waiting = false
  let pinned,
    selection,
    displayBar,
    selected,
    row,
    tab = 'choice',
    frame = 0,
    anchor
  let lastReport = '',
    stateKey = '',
    initialized = false
  const pending = []
  const grid = score($('inspect-grid'), (row, step) =>
    select(view().bars.get(displayBar)[step], row, true),
  )
  const tabs = Array.from(panel.querySelectorAll('[role=tab]'))
  const visible = () => panel.open && !document.hidden
  const timeline = () => pinned ?? stream
  const view = () => {
    const data = timeline()
    if (selection && data?.head) {
      const n = 1 + Math.floor(selection.at / 16)
      if (barStart(data, n)) return around(data, n)
    }
    return data
  }
  function stopFollowing() {
    const slot = scale === 'map' && !selection && !stream.preview ? stream.head : selected
    pinned = stream.freeze()
    selection = { at: indexOf(slot), row: primaryRow(slot, row) }
  }
  function pinCurrent() {
    if (!pinned && !stream.preview) {
      stopFollowing()
    }
  }
  const atlas = composition((bar) => {
    pinCurrent()
    mapBar = bar
    calculating = null
    $('map-progress').hidden = true
    render()
  }, visit)
  function changeScale(next) {
    scale = next
    mapBar = calculating = null
    $('map-progress').hidden = true
    stateKey = ''
    atlas.reset()
    render()
  }
  function visit(bar, step, part) {
    const data = timeline()
    const slots = around(data, bar)?.bars.get(bar)
    if (slots) {
      const choice = step ? { slot: slots[step - 1], row: part } : landmark(slots)
      pinCurrent()
      selection = { at: indexOf(choice.slot), row: choice.row }
      scale = 'bar'
      tabTo('choice')
      changeScale('bar')
      $('show-bar').focus({ preventScroll: true })
      panel.scrollTop = 0
    } else if (!pinned && stream.preview && bar <= scoreHorizon && bar > stream.head.bar) {
      calculating = bar
      $('map-progress').hidden = false
      $('map-progress').textContent = 'Рассчитываем такт ' + bar + '…'
      askFor(stream.head.bar + 1)
    }
  }
  $('show-map').onclick = () => changeScale('map')
  $('show-bar').onclick = () => {
    if (scale === 'map' && mapBar && barStart(timeline(), mapBar)) visit(mapBar)
    else changeScale('bar')
  }
  const active = () => ['running', 'pausing'].includes(player.state)
  function togglePlaybackLabel() {
    const button = $('inspect-play')
    const on = active()
    button.disabled = player.state === 'starting' || player.state === 'pausing'
    button.querySelector('span').textContent = on
      ? 'Пауза'
      : player.state === 'paused'
        ? 'Продолжить'
        : 'Включить музыку'
    button.querySelector('use').setAttribute('href', on ? '#pause' : '#play')
    button.setAttribute(
      'aria-label',
      on ? 'Пауза в музыке' : player.state === 'paused' ? 'Продолжить музыку' : 'Включить музыку',
    )
  }
  function tools() {
    const live = !stream?.preview && stream?.head
    const ready = timeline()?.head
    const pin = $('inspect-freeze')
    pin.disabled = !ready
    pin.querySelector('span').textContent = pinned ? 'Снять фиксацию' : 'Заморозить схему'
    pin.querySelector('use').setAttribute('href', pinned ? '#follow' : '#freeze')
    pin.setAttribute('aria-pressed', String(!!pinned))
    pin.title =
      (pinned ? 'Вернуться к текущему шагу' : 'Заморозить только схему, музыка продолжит играть') +
      ' (F)'
    let text = stream?.preview
      ? 'Предпросмотр без звука'
      : player.state === 'paused'
        ? 'Музыка на паузе'
        : 'Сейчас играет'
    if (pinned) text = 'Схема заморожена'
    if ($('inspect-state').textContent !== text) $('inspect-state').textContent = text
    panel.dataset.status = pinned ? 'fixed' : live && active() ? 'running' : 'idle'
    const clock = live ? stream.head : null
    $('inspect-clock').textContent = clock
      ? (pinned ? (active() ? 'Играет · ' : 'Пауза · ') : '') +
        'Такт ' +
        clock.bar +
        ' · шаг ' +
        number(clock.step + 1) +
        ' · ' +
        stamp(clock.elapsed)
      : ''
  }
  function tabTo(next, focus = false) {
    tab = next
    for (const b of tabs) {
      const on = b.id === 'tab-' + next
      b.tabIndex = on ? 0 : -1
      b.setAttribute('aria-selected', String(on))
      if (on && focus) b.focus()
    }
    $('inspect-report').setAttribute('aria-labelledby', 'tab-' + next)
    render()
  }
  function askFor(bar) {
    if (workerBusy || !worker || pinned || bar > scoreHorizon || bar !== stream.head.bar + 1) return
    workerBusy = true
    worker.postMessage({ bar })
  }
  function seekBar(dir) {
    const to = displayBar + dir
    const bar = around(timeline(), to)?.bars.get(to)
    if (!bar) return
    const chosen =
      bar.find((s) => s.choices.length) ?? bar.find((s) => s.notes.some((n) => n.note)) ?? bar[0]
    select(chosen)
  }
  function select(slot, part, focus = false) {
    if (!slot) return
    if (!pinned && !stream.preview) pinned = stream.freeze()
    selection = { at: indexOf(slot), row: primaryRow(slot, part) }
    render(focus)
  }
  function freeze() {
    if (!selected) return
    if (pinned) {
      pinned = null
      if (!stream?.preview) selection = null
      if (selection && !barStart(stream, Math.floor(selection.at / 16) + 1)) selection = null
      mapBar = null
    } else {
      calculating = null
      $('map-progress').hidden = true
      stopFollowing()
    }
    render()
  }
  function render(focus = false) {
    const data = view()
    if (!visible() || !data?.head) return
    $('inspect-wait').hidden = true
    $('inspect-data').hidden = false
    tools()
    const follow = !selection
    selected =
      (selection && atIndex(data, selection.at)) ||
      (!data.preview && tab !== 'choice' ? data.head : nextDecision(data))
    row = primaryRow(selected, selection?.row)
    displayBar = follow && !data.preview ? data.head.bar : selected.bar
    const current = data.bars.get(displayBar),
      slot = current[0],
      next = data.bars.get(displayBar + 1)
    if (data.preview && !pinned && displayBar >= stream.head.bar) askFor(stream.head.bar + 1)
    const overview = scale === 'map'
    panel.dataset.scale = scale
    $('show-bar').setAttribute('aria-pressed', String(!overview))
    $('show-map').setAttribute('aria-pressed', String(overview))
    $('composition').hidden = !overview
    $('composition-panel').hidden = !overview
    const keysHint = overview
      ? 'Стрелки выбирают такт. Enter открывает его ноты. F фиксирует схему.'
      : hints
    if ($('inspect-keys').textContent !== keysHint) $('inspect-keys').textContent = keysHint
    if (overview) {
      const ref = follow && !data.preview ? data.head : selected
      $('inspect-mode').textContent =
        scenes[ref.mode].name + (ref.mode === 2 ? ' · ' + (grounds[ref.ground] || styles[ref.style]) : '')
      $('inspect-seed').textContent =
        'Вариация ' + ref.seed + ' · ' + decimalRate(ref.rate) + ' кГц'
      panel.dataset.tab = 'map'
      atlas.draw(timeline(), ref, mapBar, !!pinned)
      return
    }
    grid(data, displayBar, selected, row, focus)
    const quick = $('quick-choice')
    quick.hidden = tab !== 'choice'
    if (!quick.hidden) {
      const notes = selected.notes.filter((n) => n.row === row && n.note).map((n) => pitch(n.note))
      const active = selected.notes.filter((n) => n.row === row)
      const sounds = active.length ? active : holding(data, selected, row)
      const n = sounds[0]
      const text = [lane(selected, row), 'шаг ' + (selected.step + 1), ...notes, lengths(sounds)]
        .filter(Boolean)
        .join(' · ')
      quick.textContent =
        text +
        ' — ' +
        (n?.across
          ? 'Синкопа через ' + (n.across === 17 ? 'тактовую черту' : 'шаг ' + n.across) + '.'
          : n?.from != null
            ? 'Нота продолжается без новой атаки.'
            : explain(selected, row))
    }
    const key = [
      slot.bar,
      slot.mode,
      slot.seed,
      row,
      tab,
      next?.[0].chord,
      next?.[0].section,
      pinned ? 'fixed' : data.preview ? 'idle' : 'live',
      !!next,
      !!current[15].actual,
    ].join('/')
    if (key !== stateKey) {
      stateKey = key
      $('inspect-mode').textContent =
        scenes[slot.mode].name + (slot.mode === 2 ? ' · ' + (grounds[slot.ground] || styles[slot.style]) : '')
      $('inspect-bar').textContent = 'Такт ' + displayBar
      $('inspect-section').textContent =
        section(slot) + ' · ' + (slot.phrase + 1) + ' из ' + rangeOf(slot)
      $('inspect-tempo').textContent = Math.round(slot.bpm) + ' уд/мин'
      $('inspect-seed').textContent =
        'Вариация ' + selected.seed + ' · ' + decimalRate(selected.rate) + ' кГц'
      $('grid-hint').textContent = pinned
        ? 'Выберите шаг или перейдите к соседнему такту. Снимок схемы сохранит это решение.'
        : data.preview
          ? 'Выберите ноту или паузу. Все партии рассчитаны локально, без воспроизведения.'
          : 'Выберите ноту или паузу, чтобы зафиксировать схему. Музыка продолжит играть.'
      panel.querySelector('.score-key [data-mark="actual"]').textContent = data.preview
        ? 'Рассчитано'
        : 'Исполнено'
      $('routing').hidden = tab !== 'signal'
      $('journey').hidden = tab === 'signal'
      panel.dataset.tab = tab
      $('bar-back').disabled = !barStart(data, displayBar - 1)
      $('bar-next').disabled = !next
      $('bar-change').disabled = !next
      $('change-title').textContent = next ? 'Переход к такту ' + (displayBar + 1) : 'Конец снимка'
      $('change-summary').textContent = advanceReason(slot, next?.[0], masks(current), masks(next))
    }
    $('attack-back').disabled = !nextAttack(data, selected, -1)
    $('attack-next').disabled = !nextAttack(data, selected)
    const future = follow && !data.preview && indexOf(selected) > indexOf(data.head)
    const title =
      (future ? 'Далее · ' : '') +
      (selected.bar === displayBar ? '' : 'Такт ' + selected.bar + ' · ') +
      'Шаг ' +
      number(selected.step + 1)
    const time = Math.round((selected.elapsed + selected.preroll) * 100)
    $('inspect-step').textContent = title + ' · ' + stamp(time / 100) + ',' + number(time % 100)
    if (tab === 'signal') {
      const map = $('routing')
      map.innerHTML = routing(data, selected, row)
      setWidths(map)
    }
    const target = $('inspect-report')
    const html = report(tab, data, selected, row)
    if (lastReport !== html) {
      const expanded = Array.from(target.querySelectorAll('details[open]'), (d) => d.dataset.open)
      const control = target.contains(document.activeElement) ? document.activeElement : null
      const detail = control?.closest('details')?.dataset.open
      lastReport = html
      target.innerHTML = html
      setWidths(target)
      for (const d of target.querySelectorAll('details')) {
        d.open = expanded.includes(d.dataset.open)
        if (detail === d.dataset.open) d.querySelector('summary').focus({ preventScroll: true })
      }
    }
  }
  function setWidths(root) {
    for (const el of root.querySelectorAll('[data-width]'))
      el.style.width = Number(el.dataset.width) + '%'
    for (const el of root.querySelectorAll('[data-left]'))
      el.style.left = Number(el.dataset.left) + '%'
  }
  function decimalRate(rate) {
    return String(rate / 1000).replace('.', ',')
  }
  function accept(packet) {
    stream.accept(packet)
    if (packet.revision && !pinned) stateKey = ''
    if (pinned) {
      tools()
      return
    }
    if (stream.preview && calculating) {
      if (stream.head.bar < calculating) {
        $('map-progress').textContent =
          'Рассчитано тактов — ' + stream.head.bar + ' из ' + calculating
        askFor(stream.head.bar + 1)
      } else visit(calculating)
      return
    }
    // Short links pre-roll only the silent inspector, one bounded
    // request at a time. Never seek a playing or paused session.
    if (stream.preview && stream.head.bar < firstBar) {
      $('inspect-wait').querySelector('span').textContent =
        'Читаем такт ' + stream.head.bar + ' из ' + firstBar + '…'
      askFor(stream.head.bar + 1)
      return
    }
    if (firstBar > 1 && stream.preview && !firstStep) firstStep = 1
    firstBar = 1
    if (firstStep > 0 && firstStep <= 16 && Number.isInteger(firstStep)) {
      const wanted = stream.bars.get(stream.head.bar)[firstStep - 1]
      selection = { at: indexOf(wanted), row: primaryRow(wanted) }
    }
    firstStep = 0
    if (openPath) {
      openPath = false
      tabTo('form')
      const d = $('inspect-report').querySelector('[data-open="path"]')
      if (d) d.open = true
    } else render()
  }
  function flush(now) {
    frame = 0
    if (!observing || !visible()) return
    const time = player.outputTime(now)
    while (pending.length && pending[0].at <= time) accept(pending.shift())
    if (pending.length) frame = requestAnimationFrame(flush)
  }
  function receive(data) {
    if (!observing || !visible()) return
    if (data.at < 0) waiting = false
    else if (waiting) return
    if (data.at < 0 || player.state === 'paused') {
      accept(data)
      return
    }
    if (pending.length >= 32) {
      // Resynchronise instead of applying a partial window after a stall.
      pending.length = 0
      waiting = true
      player.send('trace', true)
      return
    }
    pending.push(data)
    if (!frame) frame = requestAnimationFrame(flush)
  }
  function clearQueue() {
    cancelAnimationFrame(frame)
    frame = 0
    pending.length = 0
  }
  function detach() {
    serial++
    if (observing) player.send('trace', false)
    observing = false
    worker?.terminate()
    worker = null
    workerBusy = false
    clearQueue()
    session = null
    loading = false
  }
  function error(message) {
    detach()
    $('inspect-data').hidden = true
    $('inspect-wait').hidden = false
    $('inspect-wait').querySelector('span').textContent = message
    $('inspect-retry').hidden = false
  }
  async function attach(idle) {
    detach()
    const version = serial
    loading = true
    session = player.current
    if (!pinned) {
      calculating = mapBar = null
      $('map-progress').hidden = true
      atlas.reset()
      selection = null
      selected = null
      $('inspect-data').hidden = true
      $('inspect-wait').hidden = false
      $('inspect-wait').querySelector('span').textContent = 'Читаем партитуру…'
      $('inspect-retry').hidden = true
      $('inspect-freeze').disabled = true
    }
    try {
      const { module, instance } = await player.module()
      if (version !== serial || !visible()) return
      reader ??= traceReader(instance)
      stream = new Timeline(reader, idle)
      stateKey = ''
      loading = false
      if (idle) {
        worker = new Worker(new URL('./preview.js', import.meta.url), { type: 'module' })
        worker.onmessage = ({ data }) => {
          if (version !== serial) return
          workerBusy = false
          accept(data)
        }
        worker.onerror = () => {
          if (version === serial) error('Не удалось рассчитать такт. Повторите расчёт.')
        }
        worker.postMessage({ module, ...settings(instance) })
      } else {
        observing = true
        waiting = true
        player.send('trace', true)
      }
    } catch {
      if (version === serial)
        error('Не удалось открыть партитуру. Проверьте, что «Форма» запущена.')
    }
  }
  function refresh() {
    if (!initialized) return
    if (!visible()) {
      detach()
      return
    }
    togglePlaybackLabel()
    if (player.state === 'starting') return
    if (player.state === 'idle') {
      if (!worker && !loading) attach(true)
    } else if (!loading && (!observing || session !== player.current)) attach(false)
    else if (player.state === 'paused' && observing) {
      for (const data of pending) accept(data)
      clearQueue()
    }
    if (view()?.head) tools()
  }
  function open(from) {
    if (panel.open) return
    // A native dialog queues its close event. Finish the previous subscription
    // now if the next open arrives before that event is delivered.
    if (initialized) close()
    anchor = from
    for (const p of document.querySelectorAll(':popover-open')) p.hidePopover()
    initialized = true
    stateKey = lastReport = ''
    panel.scrollTop = 0
    $('inspect-report').replaceChildren()
    pinned = selection = selected = stream = null
    panel.showModal()
    document.body.classList.add('inspecting')
    updateMotion()
    refresh()
  }
  function close() {
    if (panel.open || !initialized) return
    initialized = false
    detach()
    stream = pinned = selection = selected = null
    document.body.classList.remove('inspecting')
    updateMotion()
    anchor?.focus({ preventScroll: true })
    firstBar = 1
    firstStep = 0
    scale = 'bar'
    calculating = mapBar = null
    atlas.reset()
    openPath = false
    if (new URLSearchParams(location.search).get('debug') === '1') {
      const url = new URL(location.href)
      for (const key of ['debug', 'seed', 'step', 'bar', 'view']) url.searchParams.delete(key)
      history.replaceState(null, '', url)
    }
  }
  $('inspect').onclick = () => open($('inspect'))
  $('sheet-inspect').onclick = () => open($('sheet'))
  $('inspect-close').onclick = () => panel.close()
  $('inspect-freeze').onclick = freeze
  $('inspect-play').onclick = play
  $('inspect-retry').onclick = () => {
    pinned = null
    refresh()
  }
  $('bar-back').onclick = () => seekBar(-1)
  $('bar-next').onclick = () => seekBar(1)
  $('bar-change').onclick = () => {
    seekBar(1)
    tabTo('form')
  }
  $('attack-back').onclick = () => select(nextAttack(view(), selected, -1))
  $('attack-next').onclick = () => select(nextAttack(view(), selected))
  $('inspect-report').addEventListener('click', (e) => {
    const party = e.target.closest('[data-party]')
    const jump = e.target.closest('[data-jump]')
    if (party) select(selected, +party.dataset.party)
    else if (jump) select(atIndex(view(), +jump.dataset.jump), +jump.dataset.row)
    else if (e.target.closest('summary') && !pinned && !stream?.preview) freeze()
  })
  $('inspect-save').onclick = () => {
    const overview = scale === 'map'
    const source = timeline()
    const mapData = overview && around(source, atlas.target)
    const data = mapData || view()
    const spot = mapData ? landmark(data.bars.get(atlas.target)) : { slot: selected, row }
    const item = {
      format: 'forma.trace/1',
      preview: data.preview,
      head: indexOf(data.head),
      choice: { bar: spot.slot.bar, step: spot.slot.step + 1, row: spot.row },
      ...(overview
        ? {
            composition: {
              bar: atlas.target,
              known: !!mapData,
              anchor: barStart(source, displayBar).movement,
            },
          }
        : {}),
      bars: [...data.bars.values()].sort((a, b) => a[0].bar - b[0].bar),
    }
    const url = URL.createObjectURL(new Blob([JSON.stringify(item)], { type: 'application/json' }))
    const a = document.createElement('a')
    a.href = url
    a.download = overview
      ? 'Форма — композиция, такт ' + atlas.target + '.json'
      : 'Форма — такт ' + selected.bar + ' шаг ' + (selected.step + 1) + '.json'
    a.click()
    setTimeout(() => URL.revokeObjectURL(url), 3000)
  }
  for (const b of tabs) b.onclick = () => tabTo(b.id.slice(4))
  panel.addEventListener('close', close)
  panel.addEventListener('keydown', (e) => {
    if (e.altKey || e.ctrlKey || e.metaKey || !selected) return
    const horizontal = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0
    const dir = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0
    if (e.target.closest('#inspect-scale') && horizontal) {
      e.preventDefault()
      const to = horizontal === 1 ? $('show-map') : $('show-bar')
      to.click()
      to.focus({ preventScroll: true })
      return
    }
    if (scale === 'map') {
      if (horizontal) {
        e.preventDefault()
        atlas.move(horizontal)
      }
      return
    }
    if (e.target.closest('[role=tablist]') && horizontal) {
      e.preventDefault()
      tabTo(tabs[(tabs.indexOf(e.target) + horizontal + 3) % 3].id.slice(4), true)
      return
    }
    if ((dir || horizontal) && !e.target.closest('summary')) {
      if (dir && !e.target.closest('[role=grid]')) return
      e.preventDefault()
      if (horizontal) {
        const step = atIndex(view(), indexOf(selected) + horizontal)
        if (step) select(step, row, true)
      } else {
        let next = row + dir
        while (next >= 0 && next < 8 && !lanes(selected)[next]) next += dir
        if (next >= 0 && next < 8) select(selected, next, true)
      }
    }
  })
  document.addEventListener('keydown', (e) => {
    if (
      (e.code !== 'KeyD' && !(panel.open && e.code === 'KeyF')) ||
      e.altKey ||
      e.ctrlKey ||
      e.metaKey ||
      e.repeat ||
      e.target.closest('input,select,textarea,[contenteditable]')
    )
      return
    e.preventDefault()
    if (e.code === 'KeyF') freeze()
    else if (panel.open) panel.close()
    else open($('inspect'))
  })
  function modeChanged() {
    if (visible() && player.state === 'idle') {
      readLink()
      pinned = null
      detach()
    }
  }
  return { refresh, receive, modeChanged, show: () => open($('inspect')) }
}
