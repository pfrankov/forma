// Shared audio and decision checks. Change scene after 16 s and let
// both old tails and the new tempo settle before the measurement ends.
export const seeds = [782357, 7833275, 3194661, 871776, 44444, 6666006]
export const seconds = 36
export const changeAt = 16
export const pairs = ['01', '02', '03', '10', '12', '13', '20', '21', '23', '30', '31', '32']

// Consume the very same worklet output used for forecast verification.
// Keep the original level windows, including the step between buffers.
export function transitionMeter(rate) {
  let l = 0,
    r = 0,
    c = 0,
    peak = 0,
    priorL = 0,
    priorR = 0,
    sum = 0,
    size = 0
  const levels = []
  const db = (x) => 10 * Math.log10(x)
  return {
    add(left, right) {
      for (let i = 0; i < left.length; i++) {
        const x = left[i],
          y = right[i]
        l += x * x
        r += y * y
        c += x * y
        peak = Math.max(peak, Math.abs(priorL - x), Math.abs(priorR - y))
        priorL = x
        priorR = y
        sum += x * x + y * y
        if (++size === rate) {
          levels.push(db(sum / (2 * rate)))
          size = 0
          sum = 0
        }
      }
    },
    summary() {
      if (size || levels.length !== seconds) throw Error('Incomplete transition')
      if (!levels.every(Number.isFinite)) throw Error('Silent or invalid second in transition')
      const avg = (a) => a.reduce((x, y) => x + y) / a.length
      const preDb = avg(levels.slice(6, changeAt)),
        postDb = avg(levels.slice(-9))
      const midpoint = (preDb + postDb) / 2
      const stats = {
        balanceDb: db(l / r),
        correlation: c / Math.sqrt(l * r),
        maxStep: peak,
        preDb,
        postDb,
        bridgeDb: avg(levels.slice(changeAt + 1, changeAt + 5)) - midpoint,
        troughDb: Math.min(...levels.slice(changeAt, changeAt + 6)) - midpoint,
      }
      if (!Object.values(stats).every(Number.isFinite)) throw Error('Invalid or silent channel')
      return stats
    },
  }
}

export function selection(args) {
  const filter = args.filter((s) => s !== '--pairs')
  if (args.length === filter.length) {
    if (filter.length) throw Error('node scripts/trace-check.mjs [--pairs [01 02 …]]')
    return null
  }
  if (!filter.every((s) => pairs.includes(s))) throw Error('Expected a direction such as 02 or 31')
  return filter.length ? [...new Set(filter)] : pairs
}
