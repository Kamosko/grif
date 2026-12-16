import { L, locale } from './lang.js'

const DAY = ['Nedeľa', 'Pondelok', 'Utorok', 'Streda', 'Štvrtok', 'Piatok', 'Sobota']
const DAY_EN = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']
const MON = ['januára', 'februára', 'marca', 'apríla', 'mája', 'júna', 'júla', 'augusta', 'septembra', 'októbra', 'novembra', 'decembra']
const TYPE_EN = { running: 'Run', trail_running: 'Trail run', treadmill_running: 'Treadmill run', track_running: 'Track run', cycling: 'Ride', road_biking: 'Road ride', mountain_biking: 'Mountain bike ride', indoor_cycling: 'Indoor ride', strength_training: 'Strength', walking: 'Walk', hiking: 'Hike', lap_swimming: 'Swim', open_water_swimming: 'Open water swim', yoga: 'Yoga', indoor_cardio: 'Cardio', other: 'Workout' }
const TYPE = { running: 'Beh', trail_running: 'Trailový beh', treadmill_running: 'Beh na páse', track_running: 'Beh na dráhe', cycling: 'Bicykel', road_biking: 'Cestný bicykel', mountain_biking: 'Horský bicykel', indoor_cycling: 'Trenažér', strength_training: 'Posilňovňa', walking: 'Chôdza', hiking: 'Turistika', lap_swimming: 'Plávanie', open_water_swimming: 'Plávanie vonku', yoga: 'Joga', indoor_cardio: 'Kardio', other: 'Tréning' }

// poludnie, aby posun času nezmenil deň
export const at = (d) => new Date(d.slice(0, 10) + 'T12:00:00')
const month = (x, style) => x.toLocaleDateString('en-GB', { month: style })
export const dayShort = (d) => { const x = at(d); return L(DAY[x.getDay()].slice(0, 2) + ' ' + x.getDate() + '.', DAY_EN[x.getDay()].slice(0, 3) + ' ' + x.getDate()) }
export const short = (d) => { const x = at(d); return dayShort(d) + L(' ' + (x.getMonth() + 1) + '.', ' ' + month(x, 'short')) }
export const long = (d) => { const x = at(d); return L(DAY[x.getDay()] + ' ' + x.getDate() + '. ' + MON[x.getMonth()], DAY_EN[x.getDay()] + ' ' + x.getDate() + ' ' + month(x, 'long')) }
export const iso = (x) => x.getFullYear() + '-' + String(x.getMonth() + 1).padStart(2, '0') + '-' + String(x.getDate()).padStart(2, '0')
export const type = (a) => L(TYPE, TYPE_EN)[a.type] ?? a.name ?? L('Tréning', 'Workout')
export const hm = (min) => { const m = Math.round(min); return m >= 60 ? Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0') : m + ' min' }
export const clock = (s) => { const t = Math.round(s), h = Math.floor(t / 3600), m = Math.floor(t / 60) % 60, p = (n) => String(n).padStart(2, '0'); return h ? h + ':' + p(m) + ':' + p(t % 60) : m + ':' + p(t % 60) }
export const km = (m) => (m / 1000).toLocaleString(locale(), { maximumFractionDigits: 1 }) + ' km'
export const isRun = (a) => /running/.test(a.type ?? '')
export const size = (a) => (a.distance > 500 ? km(a.distance) : hm(a.duration / 60))
export const stats = (a) => [a.distance > 500 && km(a.distance), clock(a.duration ?? 0), isRun(a) && a.distance > 500 && clock(a.duration / (a.distance / 1000)) + ' /km', a.avg_hr && L('tep ', 'HR ') + Math.round(a.avg_hr)].filter(Boolean)
const pace = (ms) => clock(1000 / ms) + ' /km', n = (d, u) => (v) => v.toLocaleString(locale(), { maximumFractionDigits: d }) + u
const GROUPS = () => [
  [L('Výkon', 'Performance'), [['fastestSplit_1000', L('Najrýchlejší 1 km', 'Fastest 1 km'), clock], ['fastestSplit_5000', L('Najrýchlejších 5 km', 'Fastest 5 km'), clock], ['fastestSplit_10000', L('Najrýchlejších 10 km', 'Fastest 10 km'), clock], ['maxSpeed', L('Najvyššie tempo', 'Top pace'), pace], ['avgGradeAdjustedSpeed', L('Tempo prepočítané na rovinu', 'Grade-adjusted pace'), pace], ['avgPower', L('Priemerný výkon', 'Average power'), n(0, ' W')], ['elevationGain', L('Nastúpané', 'Elevation gain'), n(0, ' m')]]],
  [L('Technika', 'Running form'), [['averageRunningCadenceInStepsPerMinute', L('Kadencia', 'Cadence'), n(0, L(' krokov/min', ' steps/min'))], ['avgStrideLength', L('Dĺžka kroku', 'Stride length'), (v) => n(2, ' m')(v / 100)], ['avgGroundContactTime', L('Kontakt so zemou', 'Ground contact'), n(0, ' ms')], ['avgVerticalOscillation', L('Vertikálny pohyb', 'Vertical oscillation'), n(1, ' cm')], ['avgVerticalRatio', L('Vertikálny pomer', 'Vertical ratio'), n(1, ' %')], ['avgGroundContactBalance', L('Kontakt vľavo', 'Left foot contact'), n(1, ' %')]]],
  [L('Účinok a telo', 'Effect and body'), [['aerobicTrainingEffect', L('Aeróbny efekt', 'Aerobic effect'), n(1, L(' z 5', ' of 5'))], ['anaerobicTrainingEffect', L('Anaeróbny efekt', 'Anaerobic effect'), n(1, L(' z 5', ' of 5'))], ['vO2MaxValue', 'VO2 max', n(0, '')], ['calories', L('Energia', 'Energy'), n(0, ' kcal')], ['steps', L('Kroky', 'Steps'), n(0, '')], ['avgRespirationRate', L('Dych', 'Breathing'), n(0, L(' za min', ' per min'))], ['waterEstimated', L('Odhad straty potu', 'Estimated sweat loss'), n(0, ' ml')], ['differenceBodyBattery', 'Body Battery', n(0, '')], ['maxTemperature', L('Najvyššia teplota', 'Highest temperature'), n(0, ' °C')]]],
]
export const groups = (a) => GROUPS().map(([name, f], i) => ({ name, items: [...(!i && a.hr?.drift != null && isRun(a) ? [[L('Posun tepu v 2. polovici', 'Heart rate drift in 2nd half'), n(1, ' %')(a.hr.drift)]] : []), ...f.filter(([k]) => a.more?.[k]).map(([k, l, g]) => [l, g(a.more[k])])] })).filter((g) => g.items.length)
export const laps = (a) => {
  const l = a.hr?.laps ?? [], full = l.filter((x) => x.m >= 900), v = (full.length ? full : l).map((x) => 1 / x.pace), lo = Math.min(...v) * 0.9, hi = Math.max(...v)
  return l.map((x, i) => ({ km: x.m >= 900 ? i + 1 : (x.m / 1000).toLocaleString(locale(), { maximumFractionDigits: 1 }), pace: clock(x.pace), w: Math.max(4, Math.min(100, (1 / x.pace - lo) / (hi - lo) * 100)) + '%', hr: x.hr, cad: isRun(a) ? x.cad : null, up: x.up == null ? '' : (x.up > 0 ? '+' : '') + x.up }))
}
const show = { hr: (v) => Math.round(v), hrv: (v) => Math.round(v) + ' ms', load: hm, sleep: hm }
export const ranges = (a) => (a.compare ?? []).map((r) => {
  const lo = Math.min(r.low, r.value), hi = Math.max(r.high, r.value), pad = (hi - lo || 1) * 0.35, pc = (v) => (v - lo + pad) / (hi - lo + 2 * pad) * 100
  const f = show[r.key], g = r.key === 'hrv' ? Math.round : f
  return { name: r.name, value: f(r.value), usual: g(r.low) + ' – ' + g(r.high), x: pc(r.value) + '%', l: pc(r.low) + '%', w: pc(r.high) - pc(r.low) + '%' }
})
