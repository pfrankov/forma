import {
  scenes,
  tracks,
  factoryCount,
  freeName,
  maxBytes,
  addMode,
  removeMode,
  snapshot,
  validate,
  tempos,
} from './modes.js'
import { params } from './profile.js'

export function library(p, select, store, notify) {
  const el = (id) => document.getElementById(id)
  const panel = el('library-panel'),
    collection = el('collection'),
    editor = el('editor')
  const name = el('mode-name'),
    pace = el('pace'),
    phrase = el('phrase'),
    fade = el('fade')
  const error = el('library-error')
  let draft, basePace
  function warn(text = '') {
    error.hidden = !text
    error.textContent = text
    if (text) error.scrollIntoView({ block: 'nearest' })
  }
  function choose(index) {
    panel.hidePopover()
    if (p.mode !== index) select(index)
    store()
    el('library').focus({ preventScroll: true })
  }
  function show() {
    warn()
    collection.hidden = false
    editor.hidden = true
    el('library-title').textContent = 'Мои режимы'
    el('source').textContent = scenes[p.mode].name
    const list = el('collection-list')
    list.replaceChildren()
    el('empty-library').hidden = p.packs.length > 0
    for (let i = factoryCount; i < scenes.length; i++) {
      const row = document.createElement('div')
      const pick = document.createElement('button')
      pick.type = 'button'
      pick.className = 'pick'
      const title = document.createElement('strong')
      title.textContent = scenes[i].name
      const notes = document.createElement('span')
      notes.textContent = scenes[i].mood + ' · ' + params(i, p.sound[i], 0)[1] + ' уд/мин'
      pick.append(title, notes)
      pick.setAttribute('aria-pressed', p.mode === i)
      pick.onclick = () => choose(i)
      const remove = document.createElement('button')
      remove.className = 'icon'
      remove.setAttribute('aria-label', 'Удалить ' + scenes[i].name)
      remove.innerHTML = '<svg aria-hidden="true"><use href="#trash"/></svg>'
      remove.onclick = () => {
        const confirm = document.createElement('button'),
          cancel = document.createElement('button')
        confirm.textContent = 'Удалить'
        cancel.textContent = 'Отмена'
        confirm.className = 'remove'
        confirm.setAttribute('aria-label', 'Подтвердить удаление ' + scenes[i].name)
        cancel.onclick = () => {
          row.replaceChildren(pick, remove)
          remove.focus()
        }
        confirm.onclick = () => {
          const active = removeMode(p, i)
          if (active) select(p.mode, true)
          store()
          show()
          el('create').focus({ preventScroll: true })
        }
        row.replaceChildren(pick, cancel, confirm)
        cancel.focus({ preventScroll: true })
      }
      row.append(pick, remove)
      list.append(row)
    }
  }
  panel.addEventListener('beforetoggle', (e) => {
    if (e.newState === 'open') {
      show()
      panel.scrollTop = 0
    }
  })
  function duration() {
    if (!draft?.set) return
    const bpm = pace.valueAsNumber
    const time = (bars) => {
      const s = Math.round((240 * bars) / bpm)
      return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0')
    }
    el('set-duration').textContent = pace.validity.valid
      ? 'Смена каждые ' + time(+phrase.value) + ', из них ' + time(+fade.value) + ' занимает переход.'
      : ''
  }
  for (const input of [pace, phrase, fade]) input.oninput = duration
  const buttons = el('styles')
  function paint() {
    const order = draft.set.tracks
    for (const btn of buttons.children) {
      const positions = order.flatMap((k, i) => (k === btn.value ? [i + 1] : []))
      btn.textContent = (positions.length ? positions.join(', ') + ' · ' : '') + tracks[btn.value]
      btn.setAttribute('aria-pressed', positions.length > 0)
    }
  }
  for (const key of Object.keys(tracks)) {
    const button = document.createElement('button')
    button.type = 'button'
    button.value = key
    button.onclick = () => {
      const order = draft.set.tracks
      if (order.includes(key)) {
        const rest = order.filter((k) => k !== key)
        if (!rest.length) return warn('Оставьте хотя бы один стиль.')
        draft.set.tracks = rest
      } else {
        if (order.length === 8) return warn('В сете уже восемь позиций.')
        order.push(key)
      }
      warn()
      paint()
    }
    buttons.append(button)
  }
  el('create').onclick = () => {
    draft = snapshot(p)
    const scene = scenes[p.mode]
    collection.hidden = true
    editor.hidden = false
    el('library-title').textContent = 'Новый режим'
    el('editor-base').textContent = 'На основе «' + draft.name + '» с текущим звучанием'
    name.value = freeName(draft.name)
    const [lo, hi] = tempos[scene.base]
    pace.min = lo
    pace.max = hi
    basePace = params(p.mode, p.sound[p.mode], 0)[1]
    pace.value = basePace
    el('sequence').hidden = !draft.set
    if (draft.set) {
      phrase.value = draft.set.bars
      fade.value = draft.set.blend
      paint()
      duration()
    }
    warn()
    panel.scrollTop = 0
    name.focus()
    name.select()
  }
  el('cancel-mode').onclick = () => {
    show()
    el('create').focus()
  }
  editor.onsubmit = (e) => {
    e.preventDefault()
    try {
      const file = structuredClone(draft)
      file.name = name.value.trim()
      const { min, max } = file.tempo
      const [lo, hi] = tempos[scenes[p.mode].base]
      const shift = pace.valueAsNumber - basePace
      if (shift !== 0) {
        file.tempo.min = min + shift
        file.tempo.max = max + shift
        if (file.tempo.min < lo || file.tempo.max > hi)
          file.tempo.min = file.tempo.max = pace.valueAsNumber
      }
      if (file.set) {
        file.set.bars = +phrase.value
        file.set.blend = +fade.value
      }
      choose(addMode(p, file))
      notify('Режим «' + file.name + '» добавлен')
    } catch (e) {
      warn(e.message)
    }
  }
  el('download').onclick = () => {
    const file = snapshot(p)
    const data = new Blob([JSON.stringify(file, null, 2) + '\n'], { type: 'application/json' })
    const url = URL.createObjectURL(data)
    const a = document.createElement('a')
    a.href = url
    a.download = file.name + '.forma.json'
    a.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }
  const input = el('import-file')
  el('import').onclick = () => input.click()
  input.onchange = async () => {
    const file = input.files[0]
    input.value = ''
    if (!file) return
    if (file.size > maxBytes) return warn('Режим слишком большой. Максимальный размер файла — 16 КБ.')
    el('import').disabled = true
    try {
      const data = validate(JSON.parse(await file.text()))
      data.name = freeName(data.name)
      choose(addMode(p, data))
      notify('Добавлен режим «' + data.name + '»')
    } catch (e) {
      warn(e instanceof SyntaxError ? 'Не удалось прочитать JSON. Проверьте файл режима.' : e.message)
    } finally {
      el('import').disabled = false
    }
  }
}
