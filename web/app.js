import { draw, animate, respond, available, recover, fullFrame } from './art.js'
import { scenes, daytime, landscapes, params, layerName, layers, action } from './profile.js'
import { load, save, mixer, fill } from './settings.js'
import { library } from './library.js'
import { tracks, scores, factoryCount } from './modes.js'
import { Player } from './audio.js'
import { Starts } from './starts.js'
import { liveScore } from './score.js'
import { grounds } from './decisions.js'
import { inspector } from './inspector.js'

const $ = (q) => document.querySelector(q)
const $$ = (q) => document.querySelectorAll(q)
const random = () => crypto.getRandomValues(new Uint32Array(1))[0]
const p = load()
const starts = new Starts()
let pinnedSeed = false
let seed = random(),
  day = daytime(new Date()),
  elapsed = 0,
  remaining = 0,
  seconds = 0,
  lastVolume = p.level || 45
let noticeId,
  tempo,
  ensemble,
  track,
  ground,
  changingUntil = 0,
  storageAlert = false,
  solo = null,
  dry = false

function notify(message, ms = 3200) {
  const box = $('#notice')
  box.textContent = message
  box.classList.add('show')
  clearTimeout(noticeId)
  noticeId = setTimeout(() => box.classList.remove('show'), ms)
}
function store() {
  if (!save(p) && !storageAlert) {
    notify('Браузер не сохраняет настройки. Они действуют до закрытия страницы.')
    storageAlert = true
  }
}
const player = new Player(refresh, progress, (message) => notify(message, 8000))
const sheet = liveScore(player, () => p.movement)
const config = () =>
  params(
    p.mode,
    p.sound[p.mode],
    p.adaptive ? day.sky : 0,
    solo,
    p.instruments[p.mode],
    p.nature ? (p.adaptive ? day.habitat : -1) : -2,
  )
function session(instance) {
  const params = config()
  seed = starts.prepare(instance, params, seed, pinnedSeed)
  return { seed, params }
}
function newSeed() {
  starts.clear()
  pinnedSeed = false
  seed = random()
}
const debug = inspector(player, session, play, updateMotion)
const amplitude = () => Math.pow(p.level / 100, 1.24)
function format(sec) {
  const n = Math.max(0, Math.ceil(sec))
  const pad = (x) => String(x).padStart(2, '0')
  return (
    (n >= 3600 ? Math.floor(n / 3600) + ':' : '') + pad(Math.floor(n / 60) % 60) + ':' + pad(n % 60)
  )
}
function icon(selector, name, label) {
  const button = $(selector)
  button.querySelector('use').setAttribute('href', '#' + name)
  button.setAttribute('aria-label', label)
  button.title = label
}
function status() {
  const live = player.state === 'running'
  const scene = scenes[p.mode]
  const preparing = p.mode === 2 && tempo === undefined
  const bpm = preparing ? 'Темп по треку' : Math.round(tempo ?? config()[1]) + ' уд/мин'
  const detail = ['Свободный темп', 'Без ударных', bpm, 'Без ударных'][scene.base]
  const styles = Object.values(tracks)
  const from = styles[track & 15]
  const to = styles[(track >> 4) - 1]
  const set =
    track === undefined
      ? scene.mood
      : to === from
        ? 'Сведение · ' + from.toLowerCase()
        : to
          ? from + ' → ' + to.toLowerCase()
          : grounds[ground] || from
  const text =
    player.state === 'paused'
      ? 'На паузе'
      : live && elapsed < changingUntil
        ? 'Плавный переход'
        : scene.mood
  const silent = layers.every((id) => !p.sound[p.mode][id])
  $('#mood').textContent =
    live && (p.level === 0 || silent)
      ? 'Звук выключен'
      : live && solo !== null
        ? action(p.mode, solo, ensemble) + ' · ' + layerName(p.mode, solo)
        : live && elapsed >= changingUntil && scene.base === 2
          ? set
          : text
  $('#detail').textContent =
    live || player.state === 'paused' ? format(Math.floor(elapsed)) : detail
  $('#elapsed').textContent = format(Math.floor(elapsed))
  $('#remaining').textContent = remaining ? format(remaining) : ''
  $('#duration').classList.toggle('on', !!seconds)
  $('#duration').setAttribute(
    'aria-label',
    seconds ? 'Осталось ' + format(remaining) + '. Изменить таймер' : 'Таймер',
  )
  $('#timer-description').textContent = seconds
    ? 'Осталось ' + format(remaining) + '. В конце музыка плавно стихнет.'
    : 'В конце музыка плавно стихнет. На паузе отсчёт остановится.'
  $('#nature-setting').hidden = scene.base !== 0
  $('#nature-description').textContent = !p.nature
    ? 'Только музыка.'
    : solo !== null
      ? 'В соло слышен только инструмент.'
      : p.adaptive
        ? landscapes[Math.round(day.habitat) % 4] + '. Пейзаж меняется вместе со временем суток.'
        : landscapes[4] + ' в любое время суток.'
  $('#context-description').textContent = p.adaptive
    ? (day.sky > 0.18
        ? 'Сейчас музыка ярче, а темп чуть быстрее.'
        : day.sky < -0.18
          ? 'Сейчас темп ниже, высокие частоты мягче.'
          : 'Сейчас темп и яркость близки к исходным.') +
      (preparing ? ' Начальный темп задаст первый трек.' : ' Темп сеанса — ' + bpm + '.')
    : 'Время суток не влияет на темп и яркость. Развитие музыки в течение сеанса сохраняется.'
}
const motionVisible = () =>
  p.movement &&
  !document.hidden &&
  !$('#inspector').open &&
  p.level > 0 &&
  layers.some((id) => p.sound[p.mode][id] > 0)
const wantsMotion = () => motionVisible() && available()
const outputTime = (now) => player.outputTime(now)
let following = false, recovery
function updateMotion(event) {
  const visible = wantsMotion()
  const watching = (player.state === 'running' || player.state === 'pausing') && visible
  // Give a transient allocation failure one retry in the foreground.
  // Another failure leaves the state unchanged and cannot rearm it.
  if (visible || player.state !== 'running' || !motionVisible()) clearTimeout(recovery)
  else if (event?.type === 'graphicschange') recovery = setTimeout(recover, 1500)
  if (following !== watching) {
    player.send('watch', watching)
    following = watching
  }
  animate(watching, outputTime, player.state === 'idle', !visible, player.state === 'paused')
  if (!watching) reveal()
  else if (document.fullscreenElement && !hideTimer && !playerView.classList.contains('immersive')) reveal()
}
function refresh(state) {
  if (state === 'running') recover()
  if (player.state === 'running') starts.played()
  const active = player.state === 'running' || player.state === 'pausing'
  const busy = player.state === 'starting' || player.state === 'pausing'
  const label = active ? 'Пауза' : player.state === 'paused' ? 'Продолжить' : 'Воспроизвести'
  $('#start').setAttribute('aria-busy', busy)
  icon('#start', active ? 'pause' : 'play', label)
  icon('#layer-play', active ? 'pause' : 'play', label + ' в микшере')
  $('#layer-play').setAttribute('aria-busy', busy)
  document.title = (active ? '▶ ' : '') + scenes[p.mode].name + ' — Форма'
  updateMotion()
  sheet.refresh()
  debug.refresh()
  status()
}
function progress(data) {
  if (data.type === 'trace') return debug.receive(data)
  if (data.type === 'sheet') return sheet.receive(data)
  if (data.type === 'meter') {
    if (p.movement && !document.hidden) respond(data)
    return
  }
  elapsed = data.time
  remaining = Number.isFinite(data.remaining) ? data.remaining : 0
  tempo = data.bpm
  track = data.track
  ground = data.ground
  if (data.group !== undefined && ensemble !== data.group) {
    ensemble = data.group
    showSound.lineup()
  }
  if (data.type === 'end') {
    elapsed = 0
    changingUntil = 0
    tempo = undefined
    ensemble = track = ground = undefined
    showSound.lineup()
    timer(0)
    newSeed()
    notify('Сеанс завершён')
  }
  if (!document.hidden) {
    status()
  }
}
function play() {
  player.toggle((instance) => ({
    ...session(instance),
    volume: amplitude(),
    seconds,
    solo,
    dry,
    watch: wantsMotion(),
  }))
}
function sync() {
  updateMotion()
  player.send('params', config())
  status()
}
const showSound = mixer(
  p,
  sync,
  store,
  (id, direct) => {
    if (dry !== direct) {
      dry = direct
      player.send('dry', dry)
    }
    if (solo !== id) {
      solo = id
      player.send('solo', id)
      sync()
    }
  },
  () => ensemble,
)
function select(i, changed = false) {
  if (i !== p.mode || changed) {
    clearTimeout(noticeId)
    $('#notice').classList.remove('show')
  }
  if ((changed || i !== p.mode) && player.state !== 'idle')
    changingUntil = elapsed + (scenes[i].base === 2 ? 4 : 12)
  tempo = ensemble = track = ground = undefined
  const refreshScore = changed || i !== p.mode
  if (refreshScore) sheet.reset()
  p.mode = i
  document.body.dataset.mode = scenes[i].base
  const automatic = scenes[i].base >= 2
  if (automatic && $('#sound-panel').matches(':popover-open')) $('#sound-panel').hidePopover()
  $('#settings').hidden = automatic
  $('#sheet').hidden = scenes[i].base !== 2

  $('#library').classList.toggle('chosen', i >= factoryCount)
  $('h1').classList.toggle('long', scenes[i].name.length > 14)
  $$('[data-scene]').forEach((btn, j) => btn.setAttribute('aria-pressed', j === i))
  $('h1').textContent = scenes[i].name
  draw(scenes[i].base, p.movement)
  sync()
  showSound.resetView()
  if (refreshScore) debug.modeChanged()
  refresh()
}
$$('[data-scene]').forEach(
  (btn, i) =>
    (btn.onclick = () => {
      if (p.mode === i) return
      select(i)
      store()
    }),
)
$('#sheet-play').onclick = play
$('#start').onclick = play
$('#layer-play').onclick = play
$('#variation').title = 'Новая вариация'
$('#duration').title = 'Таймер'
$('#variation').onclick = () => {
  newSeed()
  player.send('vary', seed)
  notify(
    player.state === 'idle'
      ? 'Новая вариация'
      : scenes[p.mode].base === 2
        ? 'Следующий трек войдёт плавно'
        : 'Новая вариация со следующего такта',
  )
}
function clock() {
  const now = new Date()
  day = daytime(now)
  const time = now.toLocaleTimeString('ru', { hour: '2-digit', minute: '2-digit' })
  $('time').textContent = time
  $('#context-title').textContent = day.name + ' · ' + time
  icon('#clock', day.icon, 'Время и адаптация, ' + time)
  if (p.adaptive) sync()
  else status()
}
for (const id of ['adaptive', 'nature', 'movement']) {
  const input = $('#' + id)
  input.checked = p[id]
  input.onchange = () => {
    p[id] = input.checked
    store()
    sync()
    refresh()
  }
}
function volume(level) {
  if (p.level) lastVolume = p.level
  p.level = level
  $('#level').value = level
  fill($('#level'))
  icon('#speaker', level ? 'volume' : 'mute', level ? 'Выключить звук' : 'Включить звук')
  player.send('volume', amplitude())
  updateMotion()
  status()
}
$('#level').oninput = (e) => volume(e.currentTarget.valueAsNumber)
$('#level').onchange = store
$('#speaker').onclick = () => {
  volume(p.level ? 0 : lastVolume)
  store()
}
function timer(value) {
  seconds = remaining = value
  player.send('timer', value)
  $$('.durations button').forEach((btn) =>
    btn.setAttribute('aria-pressed', +btn.value * 60 === value),
  )
  $('#clear').setAttribute('aria-pressed', !value)
  $('#time-panel').hidePopover()
  $('#minutes').value = ''
  status()
}
$$('.durations button').forEach((btn) => (btn.onclick = () => timer(+btn.value * 60)))
$('#custom').onsubmit = (e) => {
  e.preventDefault()
  timer($('#minutes').valueAsNumber * 60)
}
$('#clear').onclick = () => timer(0)
$$('[popovertarget]').forEach((btn) => {
  const panel = document.getElementById(btn.getAttribute('popovertarget'))
  panel.ontoggle = () => btn.setAttribute('aria-expanded', panel.matches(':popover-open'))
  panel.querySelector('.close').onclick = () => {
    panel.hidePopover()
    btn.focus()
  }
})
// A long look at the music needs no controls. Leave ordinary windows,
// dialogs, reduced motion and keyboard navigation untouched.
const playerView = $('#player')
for (const event of ['webglcontextlost', 'webglcontextrestored', 'graphicschange'])
  $('.shape canvas').addEventListener(event, updateMotion)
let hideTimer = 0
function reveal() {
  clearTimeout(hideTimer)
  hideTimer = 0
  playerView.classList.remove('immersive')
  if (!document.fullscreenElement || !following || player.state !== 'running') return
  hideTimer = setTimeout(() => {
    hideTimer = 0
    if (!document.fullscreenElement || !following || player.state !== 'running' ||
        document.querySelector(':popover-open, dialog[open], :focus-visible')) return
    playerView.style.setProperty('--framing', fullFrame())
    playerView.classList.add('immersive')
  }, 3200)
}
function activity() {
  if (document.fullscreenElement) reveal()
}
for (const action of ['pointermove', 'pointerdown', 'keydown', 'focusin', 'toggle'])
  document.addEventListener(action, activity, { capture: true, passive: true })
window.addEventListener('resize', activity)
$('#fullscreen').hidden = !document.fullscreenEnabled
$('#fullscreen').onclick = async () => {
  try {
    if (document.fullscreenElement) await document.exitFullscreen()
    else await document.documentElement.requestFullscreen()
  } catch {
    notify('Браузер не разрешил полноэкранный режим')
  }
}
document.onfullscreenchange = () => {
  reveal()
  icon(
    '#fullscreen',
    document.fullscreenElement ? 'restore' : 'full',
    document.fullscreenElement ? 'Выйти из полноэкранного режима' : 'На весь экран',
  )
}
document.addEventListener('keydown', (e) => {
  if (
    e.repeat ||
    e.altKey ||
    e.ctrlKey ||
    e.metaKey ||
    e.target.closest('button,input,form,[popover],dialog')
  )
    return
  if (e.code === 'Space') {
    e.preventDefault()
    play()
  }
})
document.addEventListener('visibilitychange', () => {
  if (!document.hidden) clock()
  refresh()
})
window.addEventListener('pagehide', () => {
  player.dispose()
})
library(p, select, store, notify)
function link() {
  const index = scores.indexOf(location.hash.slice(1))
  if (index === -1) return false
  const target = new URL(location.href)
  target.hash = ''
  if (pinnedSeed && !examining) target.searchParams.delete('seed')
  history.replaceState(null, '', target.pathname + target.search)
  select(index)
  store()
  return true
}
window.addEventListener('hashchange', link)
const request = new URLSearchParams(location.search)
const examining = request.get('debug') === '1' || request.get('mesh') === '1'
if (
  (examining || scores.includes(location.hash.slice(1))) &&
  /^\d{1,10}$/.test(request.get('seed')) &&
  Number(request.get('seed')) <= 0xffffffff
) {
  seed = Number(request.get('seed'))
  pinnedSeed = true
}
if (!link()) select(p.mode)
timer(0)
volume(p.level)
clock()
setInterval(clock, 60000)
if (request.get('debug') === '1') debug.show()
