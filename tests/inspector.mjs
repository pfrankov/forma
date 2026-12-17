// Drive the UI with in-memory packets from the production worklet. The host
// test binds a device-free clock and turns off HTML media before navigation.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { offline } from './offline.js'

export async function checkInspector(page, site) {
  const q = (selector) => page.locator(selector)
  const click = (selector) => q(selector).click()
  const text = (selector) => q(selector).innerText()
  const cell = (row, step) => '[data-row="' + row + '"] button[data-step="' + (step - 1) + '"]'
  await page.goto(site + '?debug=1&bar=2&step=2&seed=782357#pulse')
  // The first packet only contains the opening kick. Wait for the
  // requested second bar to finish, not an arbitrary first attack.
  await page.waitForFunction(() =>
    document.querySelector('#inspect-bar')?.textContent === 'Такт 2' &&
    document.querySelector('#inspect-grid [data-step="12"][data-mark=actual]'),
  )
  // The first two bars now establish the offbeat immediately. Check
  // the one inside voice on the bass stroke under G3.
  assert.deepEqual(
    await q('#inspect-grid [data-row]:not([hidden])').evaluateAll((rows) =>
      rows.map((row) =>
        [...row.querySelectorAll('[data-mark=actual]')].map((s) => Number(s.dataset.step) + 1),
      ),
    ),
    [
      [1, 5, 9, 13],
      [5, 13],
      [3, 7, 11, 15],
      [10],
      [3, 6, 11, 15],
      [2, 14],
      [3],
      [],
    ],
  )
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  assert.equal(await q('#inspect-grid [role=gridcell]:visible').count(), 128)
  assert.match(await text('#inspect-report'), /опорной ноте G3/)
  const widths = await q('.rank-line b').evaluateAll((nodes) =>
    nodes.map((e) => e.getBoundingClientRect().width),
  )
  assert(widths[0] < widths[1] && widths[1] < widths[2])
  await page.setViewportSize({ width: 720, height: 390 })
  const why = await q('#inspect-report .why').boundingBox()
  assert(why.y >= 0 && why.y + why.height <= 390, JSON.stringify(why))
  await page.setViewportSize({ width: 320, height: 568 })
  await click('[data-row="6"] .pick-lane')
  await click('#beat-steps button:nth-child(3)')
  assert.equal(await q(cell(6, 3)).getAttribute('aria-selected'), 'true')
  assert.match(await text('#beat-steps button:nth-child(3)'), /E♭3/)
  assert.match(await text('#inspect-report'), /G3.*шага 2.*шаге 3.*E♭3.*C2/)
  assert(
    await q('#beat-steps button').evaluateAll((nodes) =>
      nodes.every((n) => n.offsetWidth >= 44 && n.offsetHeight >= 44),
    ),
  )
  assert(
    await q('#inspect-grid em')
      .first()
      .evaluate((n) => parseFloat(getComputedStyle(n).fontSize) >= 10),
  )
  await page.setViewportSize({ width: 1360, height: 860 })
  await click(cell(6, 4))
  assert.match(await text('#inspect-report'), /держится/)
  await page.keyboard.press('ArrowLeft')
  assert.equal(await q(cell(6, 3)).getAttribute('aria-selected'), 'true')
  await click('#tab-form')
  assert.equal(await q('.harmonic-route [aria-current=step]').count(), 1)
  await page.keyboard.press('ArrowRight')
  assert.equal(await q('#tab-signal').getAttribute('aria-selected'), 'true')
  assert.match(await text('#inspect-report'), /tx-fm-52\.wav/)
  assert.equal((await q('#routing svg path.connected').count()) > 0, true)
  for (const [width, height] of [
    [320, 568],
    [390, 844],
    [720, 390],
    [768, 1024],
    [1024, 760],
    [1360, 860],
  ]) {
    await page.setViewportSize({ width, height })
    assert(
      await q('#inspector').evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
      'trace overflow at ' + width,
    )
  }
  await click('#tab-choice')
  const download = page.waitForEvent('download')
  await click('#inspect-save')
  const file = await download
  const data = JSON.parse(readFileSync(await file.path(), 'utf8'))
  assert.equal(data.format, 'forma.trace/1')
  assert.deepEqual(data.choice, { bar: 2, step: 3, row: 6 })
  assert.equal(data.preview, true)
  const support = data.bars.find((b) => b[0].bar === 2)[2]
  assert.equal(support.choices.length, 1)
  assert.deepEqual([support.reply_key, support.reply_low, support.reply_from], [55, 36, 2])
  // Force both actions into a single task, before the browser can dispatch
  // dialog.close. An obsolete Worker must not deliver to the next timeline.
  for (let i = 0; i < 3; i++) {
    await page.evaluate(() => {
      document.getElementById('inspect-close').click()
      document.getElementById('inspect').click()
    })
    await page.waitForFunction(
      () =>
        document.querySelector('#inspector[open] #inspect-report h4') &&
        document.querySelectorAll('#inspect-grid [data-mark="actual"]').length > 0,
    )
  }
  await page.keyboard.press('Escape')
  await page.waitForFunction(() => !document.body.classList.contains('inspecting'))
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await click('#sheet')
  await click('#sheet-inspect')
  await page.waitForSelector('#inspect-data')
  await page.keyboard.press('KeyD')
  await page.waitForSelector('#inspector', { state: 'hidden' })
  // Session controls remain independent of the frozen score.
  await page.keyboard.press('KeyD')
  await page.waitForSelector('#inspect-data')
  await click('#inspect-play')
  await page.waitForFunction(() => guard.messages.some((m) => m.type === 'trace' && m.value))
  const frames = []
  const stream = offline({
    mode: 2,
    report: (p) => {
      if (p.type === 'trace') frames.push({ ...p, values: Array.from(p.values) })
    },
  })
  stream.send('trace', true)
  const deliver = async (packet, clock) =>
    page.evaluate(
      ({ packet, clock }) => {
        guard.clock = clock
        packet.values = new Float32Array(packet.values)
        guard.node.port.onmessage({ data: packet })
      },
      { packet, clock },
    )
  await deliver(frames.shift(), 0)
  await page.waitForFunction(
    () => document.querySelector('#inspector').dataset.status === 'running',
  )
  for (let i = 0; i < 375 * 3; i++) stream.run()
  const beat = frames.shift()
  await deliver(beat, beat.at - 0.005)
  await page.evaluate(
    () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  )
  assert.match(await text('#inspect-clock'), /шаг 01/)
  await page.evaluate((t) => (guard.clock = t), beat.at)
  await page.waitForFunction(() =>
    document.querySelector('#inspect-clock').textContent.includes('шаг 02'),
  )
  await click(cell(5, 2))
  assert.match(await text('#inspect-state'), /заморожена/)
  assert.equal(await text('#inspect-freeze'), 'Снять фиксацию')
  const captured = await text('#inspect-report')
  for (const packet of frames) await deliver(packet, packet.at)
  await page.waitForFunction(() =>
    document.querySelector('#inspect-clock').textContent.includes('Такт 2'),
  )
  assert.equal(await text('#inspect-bar'), 'Такт 1')
  assert.equal(await text('#inspect-report'), captured)
  assert(!(await page.evaluate(() => guard.messages.some((m) => m.type === 'pause'))))
  await page.keyboard.press('KeyF')
  assert.equal(await text('#inspect-bar'), 'Такт 2')
  // A map inspection freezes a score, never the worklet. Let the
  // running transport pass a bar boundary underneath the selection.
  await click('#show-map')
  assert.equal(await q('#map-plot').getAttribute('aria-valuenow'), '2')
  assert.match(await text('#map-state'), /Такт 2 · шаг/)
  assert.equal(await q('#map-details .map-phrase').count(), 3)
  assert.match(await text('#map-details'), /Одна фраза на три голоса/)
  const lines = q('#map-details .map-phrase')
  assert.equal(await lines.nth(0).locator('i.held').count(), 7)
  assert.equal(await lines.nth(1).locator('i.held').count(), 5)
  assert.equal(await lines.nth(2).locator('i.held').count(), 2)
  const progress = await q('#bars-read rect')
    .last()
    .evaluate((e) => +e.getAttribute('x') + +e.getAttribute('width'))
  assert(progress > 20 && progress < 40)
  await click('#map-prev')
  assert.equal(await q('#map-plot').getAttribute('aria-valuenow'), '1')
  assert.match(await text('#inspect-state'), /заморожена/)
  const fixed = await text('#map-details')
  frames.length = 0
  for (let i = 0; i < 375 * 2; i++) stream.run()
  for (const packet of frames) await deliver(packet, packet.at)
  await page.waitForFunction(() =>
    document.querySelector('#inspect-clock').textContent.includes('Такт 3'),
  )
  assert.equal(await text('#map-details'), fixed)
  assert.equal(
    await q('#bars-read rect')
      .last()
      .evaluate((e) => +e.getAttribute('x') + +e.getAttribute('width')),
    progress,
  )
  assert(!(await page.evaluate(() => guard.messages.some((m) => m.type === 'pause'))))
  await page.keyboard.press('KeyF')
  assert.equal(await q('#map-plot').getAttribute('aria-valuenow'), '3')
  await click('#show-bar')
  await click('#tab-signal')
  assert.match(await text('#routing'), /dBFS/)
  await click('#inspect-play')
  await page.waitForSelector('#start[aria-label="Продолжить"]')
  await page.keyboard.press('Escape')
  await page.waitForFunction(
    () => guard.messages.filter((m) => m.type === 'trace').at(-1)?.value === false,
  )
  assert.equal(await page.evaluate(() => guard.contexts), 1)
  await page.goto(site + '?debug=1&seed=782357#neon')
  for (const [hash, title] of [
    ['neon', 'Неон'],
    ['sleep', 'Сон'],
    ['meditate', 'Медитация'],
    ['pulse', 'Пульс'],
  ]) {
    if (hash !== 'neon') await page.evaluate((name) => (location.hash = name), hash)
    await page.waitForFunction(
      (name) => document.querySelector('#inspect-mode').textContent.startsWith(name),
      title,
    )
    await page.waitForSelector('#inspect-data')
    assert.equal(await page.evaluate(() => guard.contexts), 0)
  }
  await page.evaluate(readFileSync('node_modules/axe-core/axe.min.js', 'utf8'))
  for (const tab of ['choice', 'form', 'signal']) {
    await click('#tab-' + tab)
    const failures = await page.evaluate(async () =>
      (await axe.run(document.querySelector('#inspector'))).violations
        .filter((v) => ['serious', 'critical'].includes(v.impact))
        .map((v) => [v.id, v.nodes.slice(0, 2).map((n) => n.html)]),
    )
    assert.deepEqual(failures, [], tab + ' ' + JSON.stringify(failures))
  }
  await page.keyboard.press('Escape')
  for (const [name, title, bar] of [
    ['pulse', 'Пульс', 5],
    ['sleep', 'Сон', 5],
    ['meditate', 'Медитация', 5],
    ['neon', 'Неон', 9],
    ['pulse', 'Пульс', 41],
  ]) {
    await page.goto(site + '?debug=1&view=tree&seed=782357&bar=' + bar + '#' + name)
    await page.waitForFunction(
      ([title, bar]) =>
        document.querySelector('#inspect-mode').textContent.startsWith(title) &&
        document.getElementById('inspect-bar').textContent === 'Такт ' + bar &&
        document.querySelector('#inspect-report details[data-open=path][open]'),
      [title, bar],
    )
    assert.equal(await page.evaluate(() => guard.contexts), 0)
    assert.equal(await q('#tab-form').getAttribute('aria-selected'), 'true')
    if (bar === 41) {
      assert.match(await text('#inspect-report'), /переходят от одного трека/)
      assert.equal(await q('.path-row').count(), 0)
    } else {
      assert.equal(await q('.path-row[aria-current=step]').count(), 1)
      assert.equal(await q('.path-row').count(), 5)
      if (name === 'sleep') assert.match(await text('.path-chart'), /Сон/)
      for (const width of [320, 390, 1360]) {
        await page.setViewportSize({ width, height: 760 })
        assert(await q('.path-chart').evaluate((box) => box.scrollWidth <= box.clientWidth + 1))
      }
    }
  }
  await page.goto(site + '?debug=1&seed=782357&bar=14&step=7#pulse')
  await page.waitForSelector('.note-jump')
  assert.match(await text('.note-heading'), /Синкопа/)
  assert.match(await text('.note-heading'), /1\/4/)
  assert.equal(await q(cell(5, 7)).getAttribute('data-sync'), 'start')
  assert.equal(await q(cell(5, 9)).getAttribute('data-sync'), 'carry')
  for (const [width, height] of [
    [320, 568],
    [390, 844],
    [720, 390],
    [1360, 860],
  ]) {
    await page.setViewportSize({ width, height })
    // Resizing can replace the report while the next preview bar arrives.
    // Read both guides from the mounted report in a single paint frame.
    await page.waitForFunction(([w, h]) => innerWidth === w && innerHeight === h, [width, height])
    const box = await page.evaluate(async () => {
      await document.fonts.ready
      await new Promise((resolve) => requestAnimationFrame(resolve))
      const time = document.querySelector('.note-time')
      const rule = time.querySelector('.note-rule')
      const note = rule.querySelector('b').getBoundingClientRect()
      const beat = rule.querySelector('i').getBoundingClientRect()
      return {
        overflow: time.scrollWidth - time.clientWidth,
        before: beat.left - note.left,
        after: note.right - beat.right,
        ratio: note.width / rule.getBoundingClientRect().width,
      }
    })
    assert(box.overflow <= 1, JSON.stringify({ width, box }))
    assert(
      box.before > 0 && box.after > 0 && Math.abs(box.ratio - 0.25) < 0.01,
      JSON.stringify({ width, box }),
    )
  }
  await click('.note-jump')
  assert.equal(await q(cell(5, 9)).getAttribute('aria-selected'), 'true')
  assert.match(await text('.note-jump'), /К началу/)
  await click('.note-jump')
  assert.equal(await q(cell(5, 7)).getAttribute('aria-selected'), 'true')
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await click('#inspect-close')
  await page.waitForFunction(() => !location.search)
  await checkEnsembleMap(page, site)
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await page.goto(site + '?debug=1&view=map&seed=782357&bar=3#pulse')
  await page.waitForSelector('#map-details .map-open')
  assert.match(await text('#map-details'), /Бас продолжает тему/)
  const rows = q('#map-details .map-phrase')
  assert.equal(await rows.count(), 2)
  assert.match(await rows.first().getAttribute('aria-label'), /G3 на шаге 14/)
  assert.match(await rows.last().getAttribute('aria-label'), /G2 на шаге 11/)
  assert.equal(await rows.first().locator('i.altered:nth-child(14)').count(), 1)
  assert.equal(await rows.last().locator('i.altered:nth-child(11)').count(), 1)
  await click('#map-details .map-open')
  assert.equal(await q(cell(4, 11)).getAttribute('aria-selected'), 'true')
  assert.match(await text('#inspect-report'), /из такта 1, шаг 14/)
  await click('#tab-form')
  assert.match(await text('#inspect-report'), /Тема → Ответ → Ритм → Ритм/)
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await page.goto(site + '?debug=1&view=map&seed=782357&bar=21#pulse')
  await page.waitForSelector('#map-details .map-phrase', { timeout: 25000 })
  assert.match(await text('#map-details'), /Вопрос без окончания/)
  assert.equal(await q('.map-phrase .missing').count(), 1)
  assert.equal(await q('#map-parts button').count(), 8)
  assert.equal(await q('#map-plot').getAttribute('aria-valuemax'), '48')
  assert.equal(await q('#map-plot').getAttribute('aria-valuenow'), '21')
  await page.evaluate(readFileSync('node_modules/axe-core/axe.min.js', 'utf8'))
  const issues = await page.evaluate(async () =>
    (await axe.run(document.querySelector('#inspector'))).violations
      .filter((v) => ['serious', 'critical'].includes(v.impact))
      .map((v) => [v.id, v.nodes.slice(0, 2).map((n) => n.html)]),
  )
  assert.deepEqual(issues, [])
  const saveMap = page.waitForEvent('download')
  await click('#inspect-save')
  const mapJson = JSON.parse(readFileSync(await (await saveMap).path(), 'utf8'))
  assert.equal(mapJson.preview, true)
  assert.equal(mapJson.composition.bar, 21)
  assert.equal(mapJson.composition.anchor.at(-1).end, 48)
  assert.deepEqual(mapJson.choice, { bar: 21, step: 14, row: 5 })
  for (const [width, height] of [
    [320, 568],
    [390, 844],
    [720, 390],
    [1024, 768],
    [1440, 900],
  ]) {
    await page.setViewportSize({ width, height })
    assert(await q('#inspector').evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
    assert(await q('#map-details').evaluate((el) => el.scrollWidth <= el.clientWidth + 1))
    assert(
      !(await q('#map-plot').evaluate(
        (e) => e.querySelector('svg').getBoundingClientRect().height < 65,
      )),
    )
  }
  await page.setViewportSize({ width: 390, height: 844 })
  await click('#map-disclose')
  await click('#map-parts [data-section="1"]')
  assert.equal(await q('#map-disclose').getAttribute('aria-expanded'), 'false')
  await click('.map-open')
  assert.equal(await text('#inspect-bar'), 'Такт 1')
  await click('#show-map')
  await q('#map-plot').focus()
  await page.keyboard.press('End')
  assert.match(await text('#map-state'), /48 · план/)
  await page.keyboard.press('Home')
  assert.match(await text('#map-state'), /1 · расчёт/)
  await click('#map-disclose')
  await click('#map-parts [data-section="21"]')
  await click('[data-destination="23"]')
  await click('.map-open')
  await page.waitForSelector('#inspect-grid:visible')
  assert.equal(await text('#inspect-bar'), 'Такт 23')
  assert.equal(await q(cell(5, 6)).getAttribute('aria-selected'), 'true')
  assert.match(await text('#inspect-report'), /отложенное окончание/)
  assert.equal(await page.evaluate(() => guard.contexts), 0)
  await page.setViewportSize({ width: 1360, height: 860 })
  await page.goto(site + '?player#meditate')
  await page.waitForSelector('body[data-mode="0"]')
  console.log(
    'Map → actual clock, separate freeze, past notes, future plan, omission, response, mobile, snapshot and accessibility passed',
  )
  console.log(
    'Inspector → preview, four scores, clock, freeze, resume, stereo routing, snapshot, keyboard and accessibility passed',
  )
}


// From the real score to the overview and back to the exact source
// gesture. This also exercises a sustained desk without a fresh onset.
export async function checkEnsembleMap(page, site, capture = () => {}) {
  const q = (selector) => page.locator(selector)
  for (const [mode, bar, row, at, source, caption, link] of [
    ['meditate', 3, 6, 9, 7, /B♭4.*шага 7.*шаге 9.*G4/, '.map-open'],
    ['sleep', 9, 7, 1, 10, /B♭3.*шага 10.*E♭3.*G4/, '[data-map-row="7"]'],
    ['neon', 9, 6, 12, 9, /C5.*шага 9.*G4/, '.map-open'],
  ]) {
    const url = new URL('?debug=1&view=map&seed=782357&bar=' + bar + '#' + mode, site)
    if (mode === 'neon') {
      // Let the real next bar arrive while the pointer is held. Replacing
      // an identical button between down and up used to swallow the click.
      url.searchParams.set('hold-preview', '1')
      await page.addInitScript((next) => {
        if (!new URLSearchParams(location.search).has('hold-preview')) return
        const post = Worker.prototype.postMessage
        Worker.prototype.postMessage = function (data, ...args) {
          if (data.bar !== next) return post.call(this, data, ...args)
          Worker.prototype.postMessage = post
          window.finishNextBar = () => {
            this.addEventListener('message', () => { window.nextBarReady = true }, { once: true })
            post.call(this, data, ...args)
          }
        }
      }, bar + 1)
    }
    await page.goto(url.href)
    await page.waitForSelector('#map-details ' + link, { timeout: 25000 })
    const map = q('#map-details')
    assert.match(await map.innerText(), caption, mode)
    assert.equal(await map.evaluate((el) => el.scrollWidth <= el.clientWidth + 1), true)
    assert(!/undefined|NaN|шаг 0\b/.test(await map.innerText()))
    await capture(mode + '-map')
    if (mode === 'neon') {
      await map.locator(link).hover()
      await page.mouse.down()
      try {
        await page.evaluate(() => window.finishNextBar())
        await page.waitForFunction(() => window.nextBarReady)
      } finally {
        await page.mouse.up()
      }
    } else await map.locator(link).click()
    const selected = (id, step) =>
      '#inspect-grid [data-row="' + id + '"] button[data-step="' + (step - 1) + '"][aria-selected="true"]'
    await page.waitForSelector(selected(row, at), { state: 'attached' })
    const report = q('#inspect-report')
    assert.match(await report.innerText(), caption)
    assert.equal(await report.evaluate((el) => el.scrollWidth <= el.clientWidth + 1), true)
    await capture(mode + '-source')
    await report.locator('button.note-jump[data-row="5"]').filter({ hasText: 'К ноте' }).click()
    await page.waitForSelector(selected(5, source), { state: 'attached' })
    assert.equal(await q('#inspect-bar').innerText(), 'Такт ' + bar)
  }
}
