const DAY = ['Nedeľa', 'Pondelok', 'Utorok', 'Streda', 'Štvrtok', 'Piatok', 'Sobota']
const MON = ['januára', 'februára', 'marca', 'apríla', 'mája', 'júna', 'júla', 'augusta', 'septembra', 'októbra', 'novembra', 'decembra']
const TYPE = { running: 'Beh', trail_running: 'Trailový beh', treadmill_running: 'Beh na páse', track_running: 'Beh na dráhe', cycling: 'Bicykel', road_biking: 'Cestný bicykel', mountain_biking: 'Horský bicykel', indoor_cycling: 'Trenažér', strength_training: 'Posilňovňa', walking: 'Chôdza', hiking: 'Turistika', lap_swimming: 'Plávanie', open_water_swimming: 'Plávanie vonku', yoga: 'Joga', indoor_cardio: 'Kardio', other: 'Tréning' }

// poludnie, aby posun času nezmenil deň
export const at = (d) => new Date(d.slice(0, 10) + 'T12:00:00')
export const short = (d) => { const x = at(d); return DAY[x.getDay()].slice(0, 2) + ' ' + x.getDate() + '. ' + (x.getMonth() + 1) + '.' }
export const long = (d) => { const x = at(d); return DAY[x.getDay()] + ' ' + x.getDate() + '. ' + MON[x.getMonth()] }
export const iso = (x) => x.getFullYear() + '-' + String(x.getMonth() + 1).padStart(2, '0') + '-' + String(x.getDate()).padStart(2, '0')
export const type = (a) => TYPE[a.type] ?? a.name ?? 'Tréning'
export const hm = (min) => { const m = Math.round(min); return m >= 60 ? Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0') : m + ' min' }
export const clock = (s) => { const t = Math.round(s), h = Math.floor(t / 3600), m = Math.floor(t / 60) % 60, p = (n) => String(n).padStart(2, '0'); return h ? h + ':' + p(m) + ':' + p(t % 60) : m + ':' + p(t % 60) }
export const km = (m) => (m / 1000).toLocaleString('sk', { maximumFractionDigits: 1 }) + ' km'
export const isRun = (a) => /running/.test(a.type ?? '')
export const size = (a) => (a.distance > 500 ? km(a.distance) : hm(a.duration / 60))
export const stats = (a) => [a.distance > 500 && km(a.distance), clock(a.duration ?? 0), isRun(a) && a.distance > 500 && clock(a.duration / (a.distance / 1000)) + ' /km', a.avg_hr && 'tep ' + Math.round(a.avg_hr)].filter(Boolean)
const pace = (ms) => clock(1000 / ms) + ' /km', n = (d, u) => (v) => v.toLocaleString('sk', { maximumFractionDigits: d }) + u
const GROUPS = [
  ['Výkon', [['fastestSplit_1000', 'Najrýchlejší 1 km', clock], ['fastestSplit_5000', 'Najrýchlejších 5 km', clock], ['fastestSplit_10000', 'Najrýchlejších 10 km', clock], ['maxSpeed', 'Najvyššie tempo', pace], ['avgGradeAdjustedSpeed', 'Tempo prepočítané na rovinu', pace], ['avgPower', 'Priemerný výkon', n(0, ' W')], ['elevationGain', 'Nastúpané', n(0, ' m')]]],
  ['Technika', [['averageRunningCadenceInStepsPerMinute', 'Kadencia', n(0, ' krokov/min')], ['avgStrideLength', 'Dĺžka kroku', (v) => n(2, ' m')(v / 100)], ['avgGroundContactTime', 'Kontakt so zemou', n(0, ' ms')], ['avgVerticalOscillation', 'Vertikálny pohyb', n(1, ' cm')], ['avgVerticalRatio', 'Vertikálny pomer', n(1, ' %')], ['avgGroundContactBalance', 'Kontakt vľavo', n(1, ' %')]]],
  ['Účinok a telo', [['aerobicTrainingEffect', 'Aeróbny efekt', n(1, ' z 5')], ['anaerobicTrainingEffect', 'Anaeróbny efekt', n(1, ' z 5')], ['vO2MaxValue', 'VO2 max', n(0, '')], ['calories', 'Energia', n(0, ' kcal')], ['steps', 'Kroky', n(0, '')], ['avgRespirationRate', 'Dych', n(0, ' za min')], ['waterEstimated', 'Odhad straty potu', n(0, ' ml')], ['differenceBodyBattery', 'Body Battery', n(0, '')], ['maxTemperature', 'Najvyššia teplota', n(0, ' °C')]]],
]
export const groups = (a) => GROUPS.map(([name, f]) => ({ name, items: [...(name === 'Výkon' && a.hr?.drift != null && isRun(a) ? [['Posun tepu v 2. polovici', n(1, ' %')(a.hr.drift)]] : []), ...f.filter(([k]) => a.more?.[k]).map(([k, l, g]) => [l, g(a.more[k])])] })).filter((g) => g.items.length)
export const laps = (a) => {
  const l = a.hr?.laps ?? [], full = l.filter((x) => x.m >= 900), v = (full.length ? full : l).map((x) => 1 / x.pace), lo = Math.min(...v) * 0.9, hi = Math.max(...v)
  return l.map((x, i) => ({ km: x.m >= 900 ? i + 1 : (x.m / 1000).toLocaleString('sk', { maximumFractionDigits: 1 }), pace: clock(x.pace), w: Math.max(4, Math.min(100, (1 / x.pace - lo) / (hi - lo) * 100)) + '%', hr: x.hr, cad: isRun(a) ? x.cad : null, up: x.up == null ? '' : (x.up > 0 ? '+' : '') + x.up }))
}
const show = { hr: (v) => Math.round(v), hrv: (v) => Math.round(v) + ' ms', load: hm, sleep: hm }
export const ranges = (a) => (a.compare ?? []).map((r) => {
  const lo = Math.min(r.low, r.value), hi = Math.max(r.high, r.value), pad = (hi - lo || 1) * 0.35, pc = (v) => (v - lo + pad) / (hi - lo + 2 * pad) * 100
  const f = show[r.key], g = r.key === 'hrv' ? Math.round : f
  return { name: r.name, value: f(r.value), usual: g(r.low) + ' – ' + g(r.high), x: pc(r.value) + '%', l: pc(r.low) + '%', w: pc(r.high) - pc(r.low) + '%' }
})
