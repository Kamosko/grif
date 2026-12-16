<script setup>
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import Logo from './Logo.vue'
import Settings from './Settings.vue'
import Route from './Route.vue'
import Plot from './Plot.vue'
import { groups, hm, iso, laps, long, ranges, short, size, stats, type } from './fmt.js'

const s = ref(null), fail = ref(''), busy = ref(false), key = ref(''), draft = ref(''), query = ref('')
const setup = ref(false)
const tab = ref('body'), openId = ref(null), panel = ref(true), picked = ref(null), hover = ref(null), hrAt = ref(null)
const plan = ref(''), planSaved = ref(true), fact = ref('')
const dark = ref(localStorage.dark === '1')
watch(dark, (d) => { localStorage.dark = d ? '1' : ''; document.documentElement.classList.toggle('dark', d) }, { immediate: true })

async function refresh() {
  try {
    s.value = await invoke('load')
    if (planSaved.value) plan.value = s.value.plan
  } catch (e) { fail.value = String(e) }
}
async function run(cmd, args) {
  fail.value = ''
  try { await invoke(cmd, args); return true } catch (e) { fail.value = String(e); return false } finally { await refresh() }
}
let stop
onMounted(async () => { stop = await listen('changed', refresh); refresh() })
// pole na písanie stojí mimo posuvníka, jeho šírku treba odrátať, aby sedelo s rozhovorom
watch(() => !!s.value?.connected && !setup.value, () => nextTick(() => { const c = document.getElementById('chat'); if (c) document.documentElement.style.setProperty('--bar', c.offsetWidth - c.clientWidth + 'px') }))
onUnmounted(() => stop?.())

const SPAN = 90
const today = computed(() => days.value.at(-1).date)
const month = (d) => new Date(d + 'T12:00').toLocaleDateString('sk', { month: 'long' })
const days = computed(() => {
  const by = Object.fromEntries(s.value.days.map((d) => [d.date, d]))
  return Array.from({ length: SPAN }, (_, i) => {
    const x = new Date(); x.setHours(12, 0, 0, 0); x.setDate(x.getDate() - SPAN + 1 + i)
    const date = iso(x), acts = s.value.activities.filter((a) => a.start.startsWith(date))
    return { hrv: null, rhr: null, sleep: null, ...by[date], date, acts, min: acts.reduce((m, a) => m + a.duration / 60, 0), topic: acts[0] ? acts[0].verdict ?? type(acts[0]) + ', ' + size(acts[0]) : 'Bez tréningu' }
  })
})
const shown = computed(() => { const q = query.value.trim().toLowerCase(); return q ? days.value.filter((d) => (d.topic + ' ' + d.acts.map(type).join(' ') + ' ' + s.value.messages.filter((m) => m.ts.startsWith(d.date)).map((m) => m.text).join(' ')).toLowerCase().includes(q)) : days.value })
const day = computed(() => days.value.find((d) => d.date === picked.value))
const last14 = computed(() => {
  const i = days.value.findIndex((d) => d.date === picked.value), end = i < 0 || i > SPAN - 15 ? SPAN : Math.max(14, i + 1)
  return days.value.slice(end - 14, end)
})
const at = computed(() => { const i = last14.value.findIndex((d) => d.date === picked.value); return hover.value ?? (i < 0 ? 13 : i) })
const stages = (d) => [['hlboký', d.deep, '#1F4FB8'], ['ľahký', d.light, '#7FA6F2'], ['REM', d.rem, '#B04BC4'], ['bdenie', d.awake, '#E48BD0']].filter((x) => x[1]).map(([name, v, color]) => ({ name, v, color, text: hm(v / 60) }))
const charts = computed(() => {
  const d = last14.value, now = d[at.value], b = [...d].reverse().find((x) => x.hrv_low), c = (name, v, value, usual, o) => ({ name, v, value: value ?? 'bez dát', usual, label: name + ' za 14 dní', color: 'var(--rec)', ...o })
  return [
    c('HRV v noci', d.map((x) => x.hrv), now.hrv && now.hrv + ' ms', b ? 'bežne ' + b.hrv_low + ' – ' + b.hrv_high : '', { band: b && [b.hrv_low, b.hrv_high] }),
    c('Pokojový tep', d.map((x) => x.rhr), now.rhr, '', {}),
    c('Spánok', d.map((x) => x.sleep && x.sleep / 60), now.sleep && hm(now.sleep / 60), now.sleep_score ? 'skóre ' + now.sleep_score + ' zo 100' : '', { bars: true, stages: stages(now) }),
    c('Tréning', d.map((x) => x.min || null), now.min ? hm(now.min) : 'voľno', '', { bars: true, color: 'var(--load)' }),
  ]
})
const byId = computed(() => Object.fromEntries(s.value.activities.map((a) => [a.id, a])))
const dayOf = (date) => days.value.find((d) => d.date === date)
const feed = computed(() => {
  // vybraný deň ukazuje tréningy podľa toho, kedy boli, nie kedy k nim vzniklo stanovisko
  if (day.value) return [{ date: day.value.date, items: [...[...day.value.acts].reverse().map((a) => ({ id: 'a' + a.id, role: 'verdict', a })), ...s.value.messages.filter((m) => m.role !== 'verdict' && m.ts.startsWith(day.value.date))] }]
  const g = []
  // stanovisko patrí pod deň tréningu, nie pod deň, keď vzniklo
  const by = { [today.value]: [] }
  for (const m of s.value.messages) {
    const a = byId.value[m.activity_id];
    (by[(a && m.role === 'verdict' ? a.start : m.ts).slice(0, 10)] ??= []).push({ ...m, a })
  }
  for (const date of Object.keys(by).sort()) g.push({ date, items: by[date] })
  return g
})
const syncText = computed(() => (s.value.status.syncing ? 'Sťahujem dáta z Garminu…' : 'Skontrolovať Garmin' + (s.value.lastSync ? ', naposledy ' + short(s.value.lastSync) + ' o ' + s.value.lastSync.slice(11, 16) : '')))
const level = (n) => (n >= 80 ? 'výborná' : n >= 60 ? 'dobrá' : n >= 40 ? 'znížená' : 'nízka')
const body = (d) => [['pripravenosť', d.ready?.score], ['HRV', d.hrv && d.hrv + ' ms'], ['pokojový tep', d.rhr], ['spánok', d.sleep && hm(d.sleep / 60)], ['skóre spánku', d.sleep_score], ['Body Battery', d.bb_max && d.bb_min + ' – ' + d.bb_max]]
const newest = computed(() => s.value.messages.findLast((m) => m.role === 'verdict')?.id)
const unanswered = computed(() => s.value.messages.at(-1)?.role === 'ja')
const open = computed(() => byId.value[openId.value])
const hr = computed(() => open.value?.hr?.v?.length ? open.value.hr : null)
const span = (z) => (z ? z.from + (z.to ? ' – ' + z.to : '+') : '')
const METHOD = { HR_MAX: 'podľa maximálneho tepu', HR_RESERVE: 'podľa tepovej rezervy', LACTATE_THRESHOLD: 'podľa laktátového prahu', CUSTOM: 'vlastné' }
const zones = computed(() => { const z = open.value?.zones ?? [], m = Math.max(...z); return m > 0 ? z.map((x, i) => ({ name: 'Zóna ' + (i + 1), range: span(s.value.zones?.list[i]), min: Math.round(x / 60) + ' min', w: x / m * 100 + '%' })) : [] })

function show(id) { openId.value = id; hrAt.value = null; tab.value = 'run'; panel.value = true }
function go(d) {
  setup.value = false
  picked.value = d.date === today.value ? null : d.date
  hover.value = null
  if (d.acts[0]) show(d.acts[0].id)
  else { tab.value = 'body'; openId.value = null }
  nextTick(() => document.getElementById('chat')?.scrollTo({ top: 0 }))
}
async function talk(cmd, args) {
  if (busy.value) return
  busy.value = true
  if (cmd !== 'feel') picked.value = null
  nextTick(() => document.getElementById('chat')?.scrollTo({ top: 0 }))
  await run(cmd, args)
  busy.value = false
}
function send() { const text = draft.value.trim(); if (!text || busy.value) return; draft.value = ''; talk('send', { text }) }
async function connect() { busy.value = true; if (await run('connect', { key: key.value })) key.value = ''; busy.value = false }
async function savePlan() { if (await run('save_plan', { text: plan.value })) planSaved.value = true }
async function addFact() { const text = fact.value.trim(); if (text && await run('add_fact', { text })) fact.value = '' }
const judging = reactive({})
async function judge(id) { judging[id] = true; await run('judge', { id }); judging[id] = false }
</script>

<template>
  <div v-if="!s" style="padding: 40px">{{ fail || 'Načítavam…' }}</div>

  <div v-else-if="!s.connected" class="welcome">
    <div>
      <div class="row" style="font: 700 44px/1 var(--num)"><Logo :size="52" />Grif</div>
      <h1>Jeden rozhovor o tvojom zdraví, ktorý nikdy nezačína odznova</h1>
      <p>Nenahrádza lekára a nestanovuje diagnózy.</p>
    </div>
    <form @submit.prevent="connect">
      <h2 class="big" style="font-size: 34px">Pripoj svoje hodinky</h2>
      <div>
        <label for="key"><b>Osobný kľúč z Garmin Connect</b></label>
        <input id="key" v-model="key" type="password" autocomplete="off" aria-describedby="keyinfo">
        <p id="keyinfo" class="mute">Vytvoríš ho v prehliadači na connect.garmin.com/app/settings/personalApiToken. Zvoľ platnosť na rok, Garmin ho ukáže len raz. Uloží sa do kľúčenky tohto počítača a vie dáta len čítať.</p>
      </div>
      <p v-if="s.claude">Claude Code je nainštalovaný. Grif odpovedá cez tvoje predplatné, API kľúč netreba.</p>
      <p v-else class="alert">Nenašiel som Claude Code. Nainštaluj ho a prihlás sa príkazom claude auth login.</p>
      <p v-if="fail" class="alert" role="alert">{{ fail }}</p>
      <button class="primary" style="align-self: flex-start; min-height: 48px" :disabled="busy">{{ busy ? 'Overujem kľúč…' : 'Načítať moje dáta' }}</button>
      <p class="mute small">Na stanovisko sa do Claude posielajú tvoje tréningy, spánok, HRV, poznámky a rozhovor. V nastaveniach účtu Claude si vypni používanie rozhovorov na tréning modelov.</p>
    </form>
  </div>

  <div v-else class="app">
    <nav class="spine" aria-label="Posledných 90 dní">
      <div class="brand"><Logo :size="26" />Grif</div>
      <input v-model="query" type="search" placeholder="Hľadať v dňoch" aria-label="Hľadať v dňoch">
      <div class="legend"><span><i style="width: 18px; height: 4px; border-radius: 2px; background: #8FB0F5"></i>spánok</span><span><i style="width: 18px; height: 4px; border-radius: 2px; background: #6FD3AE"></i>pripravenosť</span><span><i class="dot" style="width: 9px; height: 9px"></i>tréning</span></div>
      <div style="flex: 1; overflow-y: auto; padding: 0 8px 8px; display: flex; flex-direction: column-reverse">
        <div style="display: flex; flex-direction: column">
          <template v-for="(d, i) in shown" :key="d.date">
          <div v-if="!i || month(d.date) !== month(shown[i - 1].date)" class="month">{{ month(d.date) }}</div>
          <button class="dayrow" :aria-current="d.date === (picked ?? today)" @click="go(d)">
            <b>{{ short(d.date).replace(/ \d+\.$/, '') }}</b>
            <span style="min-width: 0"><span class="t">{{ d.topic }}</span><span class="duo"><template v-if="d.sleep_score"><span class="bb"><i :style="{ left: 0, width: d.sleep_score + '%' }"></i></span><span>{{ d.sleep_score }}</span></template><template v-if="d.ready"><span class="bb"><i class="r" :style="{ left: 0, width: d.ready.score + '%' }"></i></span><span>{{ d.ready.score }}</span></template></span></span>
            <span v-if="d.min" class="dot" :style="{ width: 5 + Math.min(d.min, 120) / 11 + 'px', aspectRatio: 1 }"></span>
          </button>
          </template>
          <p v-if="!shown.length" class="legend">Nič sa nenašlo.</p>
        </div>
      </div>
      <div class="foot">
        <button :title="syncText" :aria-label="syncText" :disabled="s.status.syncing" @click="run('sync_now')"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" :class="{ spin: s.status.syncing }"><path d="M20 11a8 8 0 0 0-14.3-4L4 9M4 4v5h5M4 13a8 8 0 0 0 14.3 4L20 15M20 20v-5h-5" /></svg></button>
        <button :title="dark ? 'Svetlý režim' : 'Tmavý režim'" :aria-label="dark ? 'Svetlý režim' : 'Tmavý režim'" @click="dark = !dark"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><template v-if="dark"><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></template><path v-else d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z" /></svg></button>
        <button title="Nastavenia" aria-label="Nastavenia" :aria-pressed="setup" @click="setup = !setup"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h9M17 7h3M4 17h3M11 17h9" /><circle cx="15" cy="7" r="2" /><circle cx="9" cy="17" r="2" /></svg></button>
      </div>
    </nav>

    <main v-if="setup"><Settings :s="s" @changed="refresh" @close="setup = false" /></main>
    <main v-else>
      <header><h1>{{ long(picked ?? today) }}</h1><div><button class="mute" :aria-expanded="panel" @click="panel = !panel">{{ panel ? 'Skryť prehľad' : 'Zobraziť prehľad' }}</button></div></header>
      <div id="chat" class="chat">
        <div class="col">
          <button v-if="day" class="ghost" style="align-self: flex-start" @click="go(dayOf(today))">‹ Späť na celý rozhovor</button>
          <p v-if="!s.messages.length && !s.status.syncing && !s.status.thinking" class="mute">Po každom novom tréningu ti sem napíšem stanovisko. Dovtedy mi napíš, na čo trénuješ a čo ťa bolí, nech viem, s kým mám do činenia.</p>
          <template v-for="g in feed" :key="g.date">
            <h2 :id="'den-' + g.date">{{ g.date === today ? 'Dnes' : long(g.date) }}</h2>
            <p v-if="day || g.date === today" class="stats"><template v-for="[n, v] in body(dayOf(g.date))" :key="n"><span v-if="v"><span class="mute">{{ n }}</span> <span class="num">{{ v }}</span></span></template></p>
            <p v-if="(day || g.date === today) && !dayOf(g.date).acts.length" class="mute">{{ day ? 'V tento deň si netrénoval.' : 'Dnes zatiaľ bez tréningu.' }}</p>
            <template v-for="m in g.items" :key="m.id">
              <section v-if="m.role === 'verdict' && m.a" class="card" :class="{ new: m.id === newest }" :aria-label="'Tréning: ' + (m.a.verdict ?? type(m.a))">
                <div><span class="small mute">{{ day ? 'Tréning' : 'Nový tréning' }}, {{ short(m.a.start) }} o {{ m.a.start.slice(11, 16) }}</span>
                  <div class="stats"><b>{{ type(m.a) }}</b><span v-for="x in stats(m.a)" :key="x" class="num">{{ x }}</span></div></div>
                <button v-if="!m.a.verdict" class="primary" style="align-self: flex-start" :disabled="judging[m.a.id] || s.status.thinking" @click="judge(m.a.id)">{{ judging[m.a.id] ? 'Hodnotím…' : 'Vyžiadať stanovisko' }}</button>
                <template v-else>
                <div><h3 class="big">{{ m.a.verdict }}</h3><p class="pre" style="margin-top: 6px">{{ m.a.why }}</p></div>
                <div v-if="m.a.compare?.length" class="ranges">
                  <div v-for="r in ranges(m.a)" :key="r.name" class="range"><span>{{ r.name }}</span><span class="num">{{ r.value }}</span><span class="track" aria-hidden="true"><i :style="{ left: r.l, width: r.w }"></i><u :style="{ left: r.x }"></u></span><span class="small mute">{{ r.usual }}</span></div>
                  <span class="small mute">Modrý pás a čísla vpravo sú tvoje bežné rozmedzie.</span>
                </div>
                <p class="pre"><b>Čo z toho plynie.</b> {{ m.a.next }}</p>
                </template>
                <div class="row">
                  <template v-if="m.a.feel"><span class="mute">Tvoj pocit: {{ m.a.feel.toLowerCase() }}</span></template>
                  <template v-else><span>Ako si sa cítil?</span><button v-for="f in ['Ľahko', 'Normálne', 'Ťažko']" :key="f" class="ghost" :disabled="busy" @click="talk('feel', { id: m.a.id, feel: f })">{{ f }}</button></template>
                  <button class="link" style="margin-left: auto" @click="show(m.a.id)">Otvoriť rozbor</button>
                </div>
              </section>
              <p v-else-if="m.role === 'ja'" class="me pre">{{ m.text }}</p>
              <p v-else class="grif pre">{{ m.text }}</p>
            </template>
          </template>
          <p v-if="s.status.thinking" role="status" class="mute">Grif hodnotí tréning…</p>
          <p v-else-if="busy" role="status" class="mute">Grif píše…</p>
          <p v-if="fail || s.status.error" class="alert" role="alert"><span>{{ fail || s.status.error }}</span><button v-if="unanswered && !busy" class="ghost" @click="talk('retry')">Skúsiť znova</button></p>
        </div>
      </div>
      <div class="composerwrap"><div class="composer">
        <form @submit.prevent="send"><input v-model="draft" aria-label="Správa pre Grifa" placeholder="Napíš, ako sa cítiš, alebo sa opýtaj" autocomplete="off"><button class="primary" :disabled="busy || !draft.trim()">Poslať</button></form>
        <p class="small mute">Grif nie je lekár. Pri bolesti na hrudi, dýchavičnosti alebo mdlobách volaj 155.</p>
      </div>
      </div>
    </main>

    <aside v-if="panel" aria-label="Prehľad">
      <div class="tabs" role="tablist"><button v-for="[id, n] in [...(open ? [['run', 'Tréning']] : []), ['body', 'Telo'], ['plan', 'Plán'], ['memory', 'Pamäť']]" :key="id" role="tab" :aria-selected="tab === id" @click="tab = id">{{ n }}</button></div>
      <div class="pane">
        <template v-if="tab === 'run' && open">
          <div><h2 class="big">{{ open.verdict ?? type(open) }}</h2><p class="mute">{{ [type(open), long(open.start).toLowerCase(), ...stats(open)].join(', ') }}</p></div>
          <p v-if="open.why && !dayOf(open.start.slice(0, 10))" class="pre">{{ open.why }}</p>
          <Route v-if="open.route" :id="open.id" />
          <div v-if="hr"><div class="head"><span>{{ hr.unit === 'km' ? 'Tep na ' + ((hrAt ?? hr.v.length - 1) + 1) + '. kilometri' : 'Tep do ' + ((hrAt ?? hr.v.length - 1) + 1) * 5 + '. minúty' }}</span><span class="num">{{ hr.v[hrAt ?? hr.v.length - 1] }}</span><span class="small mute">najvyšší {{ Math.round(open.max_hr) }}</span></div><Plot tall :v="hr.v" :on="hrAt ?? hr.v.length - 1" color="var(--load)" label="Priebeh tepu" @hover="hrAt = $event" /></div>
          <p v-else-if="open.hr?.err" class="small mute">Priebeh tepu sa nepodarilo načítať: {{ open.hr.err }}</p>
          <div v-if="laps(open).length"><h3>Po kilometroch</h3>
            <table class="laps"><thead><tr><th>km</th><th>tempo</th><th></th><th>tep</th><th v-if="laps(open)[0].cad">kad.</th><th>výška</th></tr></thead>
              <tbody><tr v-for="(l, i) in laps(open)" :key="i"><th scope="row">{{ l.km }}</th><td><b>{{ l.pace }}</b></td><td class="bar" aria-hidden="true"><i :style="{ width: l.w }"></i></td><td>{{ l.hr }}</td><td v-if="laps(open)[0].cad">{{ l.cad }}</td><td>{{ l.up }}</td></tr></tbody></table></div>
          <div v-for="g in groups(open)" :key="g.name"><h3>{{ g.name }}</h3><dl class="facts"><template v-for="[k, v] in g.items" :key="k"><dt>{{ k }}</dt><dd>{{ v }}</dd></template></dl></div>
          <div v-if="zones.length" style="display: grid; gap: 10px"><h3>Čas v tepových zónach</h3><div v-for="z in zones" :key="z.name" class="zone"><span>{{ z.name }}<br v-if="z.range"><span class="small mute">{{ z.range }}</span></span><span><i :style="{ width: z.w }"></i></span><span>{{ z.min }}</span></div></div>
          <p v-if="open.next && !dayOf(open.start.slice(0, 10))" class="pre"><b>Čo z toho plynie.</b> {{ open.next }}</p>
          <button class="ghost" style="align-self: flex-start" :disabled="judging[open.id] || s.status.thinking" @click="judge(open.id)">{{ judging[open.id] ? 'Hodnotím…' : open.verdict ? 'Vyhodnotiť znova' : 'Vyžiadať stanovisko' }}</button>
        </template>
        <template v-else-if="tab === 'body'">
          <h2 class="big">{{ long(last14[at].date) }}</h2>
          <div v-if="last14[at].ready"><div class="head"><span>Pripravenosť na tréning</span><span class="num">{{ last14[at].ready.score }}</span><span class="small mute">{{ level(last14[at].ready.score) }}</span></div>
            <div style="display: grid; gap: 4px; margin-top: 8px"><div v-for="p in last14[at].ready.parts" :key="p.name" class="part"><span>{{ p.name }}</span><span class="pbar"><i :style="{ width: p.v + '%' }"></i></span><span>{{ p.v }}</span></div></div>
            <p class="small mute" style="margin-top: 6px">Odhad Grifa oproti tvojmu bežnému stavu, nie číslo z hodiniek. Chorobu ani bolesť nepozná.</p></div>
          <div v-for="c in charts" :key="c.name"><div class="head"><span>{{ c.name }}</span><span class="num">{{ c.value }}</span><span class="small mute">{{ c.usual }}</span></div><Plot :v="c.v" :on="at" :band="c.band" :bars="c.bars" :color="c.color" :label="c.label" @hover="hover = $event" />
            <template v-if="c.stages?.length"><div class="stages" aria-hidden="true"><i v-for="x in c.stages" :key="x.name" :style="{ flex: x.v, background: x.color }"></i></div>
              <div class="stagekey small"><span v-for="x in c.stages" :key="x.name"><i :style="{ background: x.color }"></i>{{ x.name }} {{ x.text }}</span></div></template></div>
          <div class="head small mute" style="margin-top: -12px"><span>{{ short(last14[0].date) }}</span><span class="small">{{ last14[13].date === today ? 'Dnes' : short(last14[13].date) }}</span></div>
          <div v-if="s.zones"><h3>Moje tepové zóny</h3><p class="mute small">{{ s.zones.running ? 'Bežecké' : 'Všeobecné' }} zóny z Garminu{{ METHOD[s.zones.method] ? ', ' + METHOD[s.zones.method] : '' }}.</p>
            <dl class="facts"><template v-for="(z, i) in s.zones.list" :key="i"><dt><i class="zdot" :style="{ opacity: .25 + i * .18 }"></i>Zóna {{ i + 1 }}, {{ ['rozcvička', 'ľahko', 'aeróbne', 'prah', 'maximum'][i] }}</dt><dd>{{ span(z) }}</dd></template>
              <template v-for="[n, v] in [['Maximálny tep', s.zones.max], ['Laktátový prah', s.zones.threshold], ['Pokojový tep pre výpočet', s.zones.rest]]" :key="n"><template v-if="v"><dt>{{ n }}</dt><dd>{{ v }}</dd></template></template></dl></div>
        </template>
        <template v-else-if="tab === 'plan'">
          <div><h2 class="big">Cieľ a plán</h2><p class="mute">Napíš vlastnými slovami, na čo trénuješ a čo máš tento týždeň v pláne. Podľa toho hodnotím každý tréning.</p></div>
          <textarea v-model="plan" aria-label="Cieľ a plán" placeholder="Cieľ: polmaratón 11. apríla pod 1:45&#10;&#10;Utorok: intervaly 6 × 800 m&#10;Štvrtok: voľný beh 8 km, tep do 140&#10;Nedeľa: dlhý beh 18 km" @input="planSaved = false"></textarea>
          <button class="primary" style="align-self: flex-start" :disabled="planSaved" @click="savePlan">{{ planSaved ? 'Uložené' : 'Uložiť plán' }}</button>
          <div><h3>Tvoje tréningy z Garminu</h3><p class="mute small" style="margin: 4px 0 8px">Kalendár s naplánovanými tréningami osobný kľúč čítať nesmie. Toto sú tréningy, ktoré si za posledných 90 dní spustil na hodinkách.</p>
            <div class="list"><div v-for="w in s.workouts" :key="w.name" class="fact"><span>{{ w.name }}<br><span class="small">{{ w.steps.join(', ') }}</span><br><span class="small mute">naposledy {{ short(w.last) }}, spolu {{ w.count }}×</span></span></div></div>
            <p v-if="!s.workouts.length" class="mute">Zatiaľ som žiadny nenašiel.</p></div>
          <button class="ghost" style="align-self: flex-start" :disabled="busy" @click="talk('send', { text: 'Navrhni mi ďalší tréning.' })">Navrhni mi ďalší tréning</button>
        </template>
        <template v-else>
          <div><h2 class="big">Čo si o tebe pamätám</h2><p class="mute">Dôležité veci si zapíšem z rozhovoru sám. Čokoľvek môžeš zmazať.</p></div>
          <form class="row" @submit.prevent="addFact"><input v-model="fact" aria-label="Nová poznámka" placeholder="Napríklad: ľavé lýtko ma bolí po kopcoch" style="flex: 1; min-width: 0; height: 44px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--paper)"><button class="primary">Pridať</button></form>
          <div class="list"><div v-for="f in s.facts" :key="f.id" class="fact"><span>{{ f.text }}<br><span class="small mute">{{ short(f.created) }}</span></span><button class="link small" @click="run('forget', { id: f.id })">Zabudnúť</button></div></div>
        </template>
      </div>
    </aside>
  </div>
</template>
