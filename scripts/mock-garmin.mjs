// Náhradný Garmin na skúšanie bez kľúča. POST /new pridá práve odcvičený beh.
import { createServer } from 'node:http'
import { crc32 } from 'node:zlib'

const iso = (d) => d.toLocaleDateString('sv'), ago = (n) => { const d = new Date(); d.setDate(d.getDate() - n); return d }
const wave = (n, k) => Math.round(Math.sin(n * 1.7 + k) * 4)
const run = (id, when, km, pace, hr) => ({ activityId: id, startTimeLocal: when, activityType: { typeKey: 'running' }, activityName: 'Beh', distance: km * 1000, duration: km * pace * 60, averageHR: hr, maxHR: hr + 14, activityTrainingLoad: km * 11, aerobicTrainingEffect: 2.8, hrTimeInZone_1: 200, hrTimeInZone_2: km * pace * 60 - 500, hrTimeInZone_3: 300, hrTimeInZone_4: 0, hrTimeInZone_5: 0, calories: km * 68, elevationGain: km * 6, steps: km * 950, averageRunningCadenceInStepsPerMinute: 166, avgStrideLength: 96, avgVerticalOscillation: 8.4, avgVerticalRatio: 8.7, avgGroundContactTime: 262, avgPower: 284, anaerobicTrainingEffect: 0.3, vO2MaxValue: 47, fastestSplit_1000: pace * 58, fastestSplit_5000: pace * 296, maxSpeed: 3.4, minTemperature: 3, maxTemperature: 7, waterEstimated: km * 90 })
const acts = Array.from({ length: 40 }, (_, i) => run(1000 - i, `${iso(ago(1 + i * 2))} 07:10:00`, i % 4 === 1 ? 16 : 7, 6.3, 131 + wave(i, 1)))
const days = (from, to) => { const out = []; for (let d = new Date(from + 'T12:00'); iso(d) <= to; d.setDate(d.getDate() + 1)) out.push([iso(d), Math.round((Date.now() - d) / 864e5)]); return out }

function fit(a) {
  const n = Math.floor(a.duration / 10), data = [], t0 = 1134000000
  data.push(Buffer.from([0x40, 0, 0, 20, 0, 7, 253, 4, 0x86, 3, 1, 0x02, 5, 4, 0x86, 4, 1, 0x02, 2, 2, 0x84, 0, 4, 0x85, 1, 4, 0x85]))
  for (let i = 0; i <= n; i++) { const b = Buffer.alloc(21), k = 2 ** 31 / 180, g = i / n * 5.8; b.writeInt32LE(Math.round((48.139 + Math.sin(g) * 0.009 + Math.sin(g * 3) * 0.002) * k), 13); b.writeInt32LE(Math.round((17.106 + Math.cos(g) * 0.016) * k), 17); b[10] = 83; b.writeUInt16LE(Math.round((180 + Math.sin(i / 20) * 9 + 500) * 5), 11); b.writeUInt32LE(t0 + i * 10, 1); b[5] = a.averageHR - 6 + Math.round(i / n * 12); b.writeUInt32LE(Math.round(a.distance * 100 * (i + Math.sin(i / 15) * 3 * (i < n - 5)) / n) >>> 0, 6); data.push(b) }
  const body = Buffer.concat(data), h = Buffer.alloc(12); h[0] = 12; h[1] = 0x10; h.writeUInt16LE(2132, 2); h.writeUInt32LE(body.length, 4); h.write('.FIT', 8)
  const T = [0, 0xCC01, 0xD801, 0x1400, 0xF001, 0x3C00, 0x2800, 0xE401, 0xA001, 0x6C00, 0x7800, 0xB401, 0x5000, 0x9C01, 0x8801, 0x4400]
  const all = Buffer.concat([h, body]); let c = 0
  for (const x of all) for (const k of [x & 15, x >> 4]) { const t = T[c & 15]; c = (c >> 4) & 0xFFF; c = c ^ t ^ T[k] }
  const crc = Buffer.alloc(2); crc.writeUInt16LE(c); return Buffer.concat([all, crc])
}
function zip(name, d) {
  const n = Buffer.from(name), l = Buffer.alloc(30), c = Buffer.alloc(46), e = Buffer.alloc(22), sum = crc32(d)
  l.writeUInt32LE(0x04034b50, 0); l.writeUInt16LE(20, 4); l.writeUInt32LE(sum, 14); l.writeUInt32LE(d.length, 18); l.writeUInt32LE(d.length, 22); l.writeUInt16LE(n.length, 26)
  c.writeUInt32LE(0x02014b50, 0); c.writeUInt16LE(20, 4); c.writeUInt16LE(20, 6); c.writeUInt32LE(sum, 16); c.writeUInt32LE(d.length, 20); c.writeUInt32LE(d.length, 24); c.writeUInt16LE(n.length, 28)
  e.writeUInt32LE(0x06054b50, 0); e.writeUInt16LE(1, 8); e.writeUInt16LE(1, 10); e.writeUInt32LE(46 + n.length, 12); e.writeUInt32LE(30 + n.length + d.length, 16)
  return Buffer.concat([l, n, d, c, n, e])
}

createServer((q, r) => {
  const u = new URL(q.url, 'http://x'), p = u.pathname, g = (k) => u.searchParams.get(k), json = (x) => { r.setHeader('Content-Type', 'application/json'); r.end(JSON.stringify(x)) }
  console.log(q.method, q.url)
  if (p.endsWith('/token')) return q.headers.authorization === 'ApiKey zly' ? r.writeHead(401).end() : r.end(`a.${Buffer.from(JSON.stringify({ exp: Date.now() / 1000 + 86400 })).toString('base64url')}.c`)
  if (p === '/new') { acts.unshift(run(2000 + acts.length, `${iso(new Date())} ${new Date().toTimeString().slice(0, 8)}`, 5.5, 6.4, 142)); return r.end('ok\n') }
  if (p.includes('/hrv/daily/')) { const [f, t] = p.split('/').slice(-2); return json({ hrvSummaries: days(f, t).map(([d, n]) => ({ calendarDate: d, lastNightAvg: n < 3 ? 41 + n * 3 : 58 + wave(n, 0), baseline: { balancedLow: 52, balancedUpper: 64 } })) }) }
  if (p.includes('dailySleepSummaries')) return json(days(g('startDate'), g('endDate')).map(([d, n]) => ({ calendarDate: d, sleepTimeSeconds: (n < 3 ? 5.8 + n * 0.3 : 7.2 + wave(n, 2) / 10) * 3600 | 0, sleepScores: { overall: { value: n < 3 ? 55 + n * 6 : 82 + wave(n, 2) } }, deepSleepSeconds: 4200, lightSleepSeconds: 14400, remSleepSeconds: 5400, awakeSleepSeconds: 900 })))
  if (p.includes('dailysummaries')) return json({ data: days(g('startDate'), g('endDate')).map(([d, n]) => ({ calendarDate: d, heartRate: { restingValue: n < 3 ? 54 - n : 48 + wave(n, 3) / 4 | 0 }, stress: { avgLevel: 30 } })) })
  if (p.includes('/heartRateZones/')) return json([{ sport: 'RUNNING', trainingMethod: 'HR_MAX', zone1Floor: 95, zone2Floor: 114, zone3Floor: 133, zone4Floor: 152, zone5Floor: 171, maxHeartRateUsed: 190, restingHeartRateUsed: 48, lactateThresholdHeartRateUsed: 168 }])
  if (p.includes('/bodyBattery/')) return json(days(g('startDate'), g('endDate')).map(([d, n]) => ({ date: d, bodyBatteryValueDescriptorDTOList: [{ bodyBatteryValueDescriptorIndex: 0, bodyBatteryValueDescriptorKey: 'bodyBatteryTimestamp' }, { bodyBatteryValueDescriptorIndex: 1, bodyBatteryValueDescriptorKey: 'bodyBatteryLevel' }], bodyBatteryValuesArray: [[1, 20 + wave(n, 1)], [2, n < 3 ? 46 + n * 8 : 80 + wave(n, 0)]] })))
  if (p.includes('/search/activities')) return json(acts.filter((a) => a.startTimeLocal.slice(0, 10) >= g('startDate')).slice(+g('start'), +g('start') + +g('limit')))
  if (p.endsWith('/workouts')) return json(+p.split('/').at(-2) % 3 ? [] : [{ workoutName: +p.split('/').at(-2) % 2 ? 'Intervaly 6 × 800 m' : 'Voľný beh 7 km', sport: 'RUNNING', steps: [{ stepIndex: 0, name: 'Rozcvička', intensity: 'WARMUP', durationType: 'TIME', durationValue: 600 }, { stepIndex: 1, intensity: 'ACTIVE', durationType: 'DISTANCE', durationValue: 800 }] }])
  const a = p.includes('/download-service/') && acts.find((a) => p.endsWith('/' + a.activityId))
  if (a && !(q.headers.accept ?? '').includes('x-zip-compressed')) return r.writeHead(406).end()
  if (a) return r.end(zip(a.activityId + '_ACTIVITY.fit', fit(a)))
  r.writeHead(404).end()
}).listen(4599, '127.0.0.1', () => console.log('náhradný Garmin na http://127.0.0.1:4599'))
