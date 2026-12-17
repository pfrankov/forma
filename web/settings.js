import { scenes, layerName, layers, action } from './profile.js'
import { factoryCount, limit, percent, sceneOf, freeName } from './modes.js'
const key = 'forma.preferences.2'
// Import by score ID exactly once. Keep stored edits attached to their score.
function readSettings() {
  const current = localStorage.getItem(key)
  if (current) return { p: JSON.parse(current) || {} }
  const old = JSON.parse(localStorage.getItem('forma.preferences'))
  if (!old || typeof old !== 'object') return { p: {} }
  const ids = ['work', 'meditate', 'sleep', 'pulse', 'neon']
  const count = old.factoryCount === 5 ? 5 : 4
  const slots = scenes.map(({ file }) => ids.slice(0, count).indexOf(file.score))
  for (const a of Array.isArray(old.sound) ? old.sound : []) {
    if (Array.isArray(a) && a.length === 15) a.push(a[8], a[10])
  }
  if (!old.instruments)
    for (const [i, slot] of slots.entries()) {
      const a = old.sound?.[slot]
      if (Array.isArray(a) && a[8] === 0 && layers.some((k) => a[k] > 0))
        a[8] = scenes[i].default[8]
    }
  return { p: old, slots, count }
}
export function load() {
  scenes.length = factoryCount
  let data = { p: {} }
  try {
    data = readSettings()
  } catch {}
  const { p, slots = scenes.map((_, i) => i), count = factoryCount } = data
  const migrated = Boolean(data.slots)
  if (Array.isArray(p.packs)) {
    for (const [i, file] of p.packs.slice(0, limit).entries()) {
      try {
        if (migrated && file?.score === 'pulse') {
          delete file.sound
          delete file.players
        }
        const scene = sceneOf(file)
        const unique = freeName(scene.name)
        if (unique !== scene.name) {
          if (!migrated) continue
          scene.name = file.name = unique
        }
        scenes.push(scene)
        slots.push(count + i)
      } catch {
        // A missing score cannot donate its controls to the next valid one.
      }
    }
  }
  const prefs = {
    factoryCount,
    mode: Number.isInteger(p.mode) && p.mode >= 0 ? Math.max(0, slots.indexOf(p.mode)) : 0,
    packs: scenes.slice(factoryCount).map((scene) => scene.file),
    level: percent(p.level) ? p.level : 45,
    adaptive: p.adaptive !== false,
    nature: p.nature !== false,
    movement:
      typeof p.movement === 'boolean'
        ? p.movement
        : !matchMedia('(prefers-reduced-motion: reduce)').matches,
    instruments: scenes.map((scene, i) =>
      Object.fromEntries(
        layers
          .filter((id) => scene.instruments[id])
          .map((id) => [
            id,
            scene.instruments[id].map((v, k) => {
              const saved = p.instruments?.[slots[i]]?.[id]?.[k]
              return percent(saved) ? saved : v
            }),
          ]),
      ),
    ),
    sound: scenes.map((scene, i) =>
      scene.default.map((value, k) => {
        if (scene.base >= 2) return value
        const saved = p.sound?.[slots[i]]?.[k]
        const allowed = !layers.includes(k) || scene.instruments[k]
        return allowed && percent(saved) ? saved : value
      }),
    ),
  }
  if (migrated) save(prefs)
  return prefs
}
export function save(p) {
  try {
    localStorage.setItem(key, JSON.stringify(p))
    return true
  } catch {
    return false
  }
}

const controls = [
  ['Энергия', 'Спокойнее', 'Активнее'],
  ['Яркость', 'Теплее', 'Светлее'],
  ['Отражения', 'Сухо', 'Объёмно'],
  ['Касание', 'Мягкое', 'Чёткое'],
  ['Материал', 'Матовый', 'Ясный'],
  ['Затухание', 'Короткое', 'Долгое'],
  [],
  [],
  [],
  [],
  [],
  ['Ширина стерео', 'Уже', 'Шире'],
  ['Шлейф', 'Чистый звук', 'Рассеянный'],
  ['Глубина сцены', 'Один план', 'Несколько планов'],
  ['Развитие фразы', 'Спокойнее', 'Активнее'],
  [],
  [],
]
const groups = [[0, 1, 14], [3, 4, 5], [13, 2, 11, 12], layers]
export function fill(input) {
  input.style.setProperty('--pct', input.value + '%')
  input.setAttribute('aria-valuetext', input.value + ' %')
}
const familyControls = (id) => [
  [
    {
      6: 'Щипок',
      7: 'Щипок',
      8: 'Нарастание',
      9: 'Касание',
      10: 'Нажим смычка',
      15: 'Удар',
      16: 'Подача воздуха',
    }[id],
    'Мягче',
    'Сильнее',
  ],
  ['Окраска', 'Темнее', 'Светлее'],
  ['Затухание', 'Короче', 'Дольше'],
  ['Расстояние', 'Ближе', 'Дальше'],
  ['Баланс', 'Левее', 'Правее'],
]
export function mixer(p, apply, store, listen, roster) {
  const get = (q) => document.querySelector(q)
  const container = get('#sliders'),
    panel = get('#sound-panel')
  const tabs = get('.groups'),
    buttons = [...tabs.querySelectorAll('button')]
  const reset = get('#reset'),
    direct = get('#direct'),
    one = get('#one'),
    back = get('#instruments')
  let group = 0,
    selected = null,
    dry = false,
    detail = null
  function label(button, id) {
    const verb = action(p.mode, id, roster())
    if (button.textContent !== verb) button.textContent = verb
    button.setAttribute('aria-label', verb + ' — ' + layerName(p.mode, id).toLowerCase())
    button.title =
      verb === 'Соло' ? 'Текущая партия в одиночку' : 'Короткий пример вне текущей партии'
  }
  function lineup() {
    if (detail !== null) label(one, detail)
    for (const b of container.querySelectorAll('.solo')) label(b, Number(b.dataset.layer))
  }
  function preview(id, bypass) {
    selected = id
    dry = bypass
    direct.setAttribute('aria-pressed', dry)
    const note = get('#sound-hint')
    if (group === 2)
      note.textContent = dry
        ? 'Прямой звук. Верните сцену, чтобы услышать изменения.'
        : 'Сравните со звуком без сцены. При закрытии панели пространство вернётся.'
    if (detail !== null)
      note.textContent = dry
        ? 'Без сцены расстояние и баланс не слышны.'
        : 'В центре — общие настройки режима.'
    one.setAttribute('aria-pressed', id !== null && detail === id)
    for (const btn of container.querySelectorAll('.solo')) {
      const active = Number(btn.dataset.layer) === id
      btn.setAttribute('aria-pressed', active)
      btn.closest('.track').classList.toggle('dim', id !== null && !active)
    }
    listen(id, dry)
  }
  function endPreview() {
    if (dry || selected !== null) preview(null, false)
  }
  panel.addEventListener('beforetoggle', (e) => {
    if (e.newState === 'closed') {
      endPreview()
      if (detail !== null) {
        detail = null
        show()
      }
    }
  })
  function scrollHint() {
    container.classList.toggle(
      'below',
      container.scrollTop + container.clientHeight + 2 < container.scrollHeight,
    )
    container.classList.toggle('above', container.scrollTop > 0)
  }
  container.onscroll = scrollHint
  new ResizeObserver(() => requestAnimationFrame(scrollHint)).observe(container)
  const untouched = (id) =>
    p.instruments[p.mode][id].every((v, i) => v === scenes[p.mode].instruments[id][i])
  function changed() {
    const instruments = p.instruments[p.mode]
    reset.disabled =
      detail === null
        ? p.sound[p.mode].every((v, i) => v === scenes[p.mode].default[i]) &&
          Object.keys(instruments).every(untouched)
        : untouched(detail)
  }
  function slider(parent, values, id, title, low, high, individual = false, soloButton = null) {
    const label = document.createElement('label')
    label.className = 'control'
    label.innerHTML =
      '<span class="caption">' +
      (low ? '<span>' + title + '</span>' : '') +
      '<output aria-hidden="true"></output></span><input aria-label="' +
      title +
      '" type="range" min="0" max="100">' +
      (low ? '<span class="scale"><span>' + low + '</span><span>' + high + '</span></span>' : '')
    const input = label.querySelector('input'),
      output = label.querySelector('output')
    input.value = values[id]
    if (individual) label.classList.add('relative')
    function draw() {
      fill(input)
      const value = input.valueAsNumber
      if (soloButton) {
        soloButton.disabled = value === 0
        if (soloButton.disabled && selected === id) preview(null, dry)
      }
      if (individual) {
        const delta = (value - 50) * 2
        output.textContent = delta === 0 ? 'Авто' : (delta > 0 ? '+' : '−') + Math.abs(delta)
        input.setAttribute(
          'aria-valuetext',
          delta === 0 ? 'Авто' : (delta < 0 ? low : high) + ' на ' + Math.abs(delta),
        )
      } else output.textContent = input.value + '%'
    }
    input.oninput = () => {
      values[id] = input.valueAsNumber
      draw()
      changed()
      apply()
    }
    input.onchange = store
    draw()
    parent.append(label)
  }
  function track(id) {
    const title = layerName(p.mode, id)
    const row = document.createElement('div')
    row.className = 'track'
    const edit = document.createElement('button')
    edit.className = 'instrument'
    edit.dataset.layer = id
    edit.classList.toggle('edited', !untouched(id))
    edit.setAttribute('aria-label', 'Настроить — ' + title.toLowerCase())
    edit.textContent = title
    edit.onclick = () => {
      if (selected !== null && selected !== id) preview(null, dry)
      detail = id
      show()
      back.focus({ preventScroll: true })
    }
    row.append(edit)
    const solo = document.createElement('button')
    solo.className = 'solo'
    label(solo, id)
    solo.dataset.layer = id
    solo.onclick = () => preview(selected === id ? null : id, dry)
    slider(row, p.sound[p.mode], id, title, null, null, false, solo)
    row.append(solo)
    container.append(row)
  }
  function show() {
    const scene = scenes[p.mode],
      inside = detail !== null
    const compare = group >= 2
    get('#layer-play').hidden = !compare
    direct.hidden = !compare
    tabs.hidden = inside
    get('.inspect').hidden = !inside
    get('#sound-title').textContent = inside ? layerName(p.mode, detail) : 'Звучание'
    if (!inside && group !== 2)
      get('#sound-hint').textContent =
        group === 3
          ? 'Соло выделяет партию. Пример играет отдельно. Для настройки нажмите на инструмент.'
          : 'Для режима «' + scene.name + '». Изменения сохраняются на этом устройстве.'
    buttons.forEach((b, i) => b.setAttribute('aria-pressed', i === group))
    reset.textContent = inside
      ? 'Сбросить правки'
      : compare
        ? 'Сбросить режим'
        : 'Вернуть исходное звучание'
    container.replaceChildren()
    if (inside) {
      one.disabled = p.sound[p.mode][detail] === 0
      label(one, detail)
      familyControls(detail).forEach(([name, left, right], i) =>
        slider(container, p.instruments[p.mode][detail], i, name, left, right, true),
      )
    } else {
      for (const id of groups[group]) {
        if (group === 3) {
          if (scene.instruments[id]) track(id)
        } else slider(container, p.sound[p.mode], id, ...controls[id])
      }
    }
    container.scrollTop = 0
    preview(selected, dry)
    scrollHint()
    changed()
  }
  reset.onclick = () => {
    if (detail !== null) p.instruments[p.mode][detail] = [...scenes[p.mode].instruments[detail]]
    else {
      p.sound[p.mode] = [...scenes[p.mode].default]
      p.instruments[p.mode] = structuredClone(scenes[p.mode].instruments)
      endPreview()
    }
    show()
    apply()
    store()
  }
  direct.onclick = () => preview(selected, !dry)
  one.onclick = () => preview(selected === detail ? null : detail, dry)
  back.onclick = () => {
    const prev = detail
    detail = null
    show()
    container.querySelector('.instrument[data-layer="' + prev + '"]').focus()
  }
  buttons.forEach(
    (b, i) =>
      (b.onclick = () => {
        if (i === group) return
        endPreview()
        group = i
        show()
      }),
  )
  return {
    lineup,
    resetView() {
      endPreview()
      detail = null
      show()
    },
  }
}
