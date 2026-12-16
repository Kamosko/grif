<script setup>
import { computed, nextTick, onMounted, onUnmounted, reactive, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import Logo from './Logo.vue'
import Settings from './Settings.vue'
import Route from './Route.vue'
import Plot from './Plot.vue'
import { L, lang, locale } from './lang.js'
import { dayShort, groups, hm, iso, laps, long, ranges, short, size, stats, type } from './fmt.js'

const s = ref(null), fail = ref(''), busy = ref(false), key = ref(''), draft = ref(''), query = ref('')
const setup = ref(false)
const tab = ref('body'), openId = ref(null), panel = ref(true), picked = ref(null), hover = ref(null), hrAt = ref(null)
const plan = ref(''), planSaved = ref(true), fact = ref('')
const dark = ref(localStorage.dark === '1')
watch(dark, (d) => { localStorage.dark = d ? '1' : ''; document.documentElement.classList.toggle('dark', d) }, { immediate: true })

async function refresh() {
  try {
    const d = await invoke('load')
    // kým si jazyk nikto nevybral: doterajší používateľ ostáva pri slovenčine, nový dostane jazyk systému
    lang.value = d.lang ?? (d.connected || /^(sk|cs)/.test(navigator.language) ? 'sk' : 'en')
    s.value = d
    if (!d.lang) await invoke('save_setting', { key: 'lang', value: lang.value })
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
const month = (d) => new Date(d + 'T12:00').toLocaleDateString(locale(), { month: 'long' })
const days = computed(() => {
  const by = Object.fromEntries(s.value.days.map((d) => [d.date, d]))
  return Array.from({ length: SPAN }, (_, i) => {
    const x = new Date(); x.setHours(12, 0, 0, 0); x.setDate(x.getDate() - SPAN + 1 + i)
    const date = iso(x), acts = s.value.activities.filter((a) => a.start.startsWith(date))
    return { hrv: null, rhr: null, sleep: null, ...by[date], date, acts, min: acts.reduce((m, a) => m + a.duration / 60, 0), topic: acts[0] ? acts[0].verdict ?? type(acts[0]) + ', ' + size(acts[0]) : L('Bez tréningu', 'Rest day') }
  })
})
const shown = computed(() => { const q = query.value.trim().toLowerCase(); return q ? days.value.filter((d) => (d.topic + ' ' + d.acts.map(type).join(' ') + ' ' + s.value.messages.filter((m) => m.ts.startsWith(d.date)).map((m) => m.text).join(' ')).toLowerCase().includes(q)) : days.value })
const day = computed(() => days.value.find((d) => d.date === picked.value))
const last14 = computed(() => {
  const i = days.value.findIndex((d) => d.date === picked.value), end = i < 0 || i > SPAN - 15 ? SPAN : Math.max(14, i + 1)
  return days.value.slice(end - 14, end)
})
const at = computed(() => { const i = last14.value.findIndex((d) => d.date === picked.value); return hover.value ?? (i < 0 ? 13 : i) })
const stages = (d) => [[L('hlboký', 'deep'), d.deep, '#1F4FB8'], [L('ľahký', 'light'), d.light, '#7FA6F2'], ['REM', d.rem, '#B04BC4'], [L('bdenie', 'awake'), d.awake, '#E48BD0']].filter((x) => x[1]).map(([name, v, color]) => ({ name, v, color, text: hm(v / 60) }))
const charts = computed(() => {
  const d = last14.value, now = d[at.value], b = [...d].reverse().find((x) => x.hrv_low), c = (name, v, value, usual, o) => ({ name, v, value: value ?? L('bez dát', 'no data'), usual, label: name + L(' za 14 dní', ' over 14 days'), color: 'var(--rec)', ...o })
  return [
    c(L('HRV v noci', 'Overnight HRV'), d.map((x) => x.hrv), now.hrv && now.hrv + ' ms', b ? L('bežne ', 'usually ') + b.hrv_low + ' – ' + b.hrv_high : '', { band: b && [b.hrv_low, b.hrv_high] }),
    c(L('Pokojový tep', 'Resting heart rate'), d.map((x) => x.rhr), now.rhr, '', {}),
    c(L('Spánok', 'Sleep'), d.map((x) => x.sleep && x.sleep / 60), now.sleep && hm(now.sleep / 60), now.sleep_score ? L('skóre ', 'score ') + now.sleep_score + L(' zo 100', ' of 100') : '', { bars: true, stages: stages(now) }),
    c(L('Tréning', 'Training'), d.map((x) => x.min || null), now.min ? hm(now.min) : L('voľno', 'rest'), '', { bars: true, color: 'var(--load)' }),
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
const syncText = computed(() => (s.value.status.syncing ? L('Sťahujem dáta z Garminu…', 'Downloading from Garmin…') : L('Skontrolovať Garmin', 'Check Garmin') + (s.value.lastSync ? L(', naposledy ', ', last ') + short(s.value.lastSync) + L(' o ', ' at ') + s.value.lastSync.slice(11, 16) : '')))
const level = (n) => (n >= 80 ? L('výborná', 'excellent') : n >= 60 ? L('dobrá', 'good') : n >= 40 ? L('znížená', 'reduced') : L('nízka', 'low'))
const body = (d) => [[L('pripravenosť', 'readiness'), d.ready?.score], ['HRV', d.hrv && d.hrv + ' ms'], [L('pokojový tep', 'resting HR'), d.rhr], [L('spánok', 'sleep'), d.sleep && hm(d.sleep / 60)], [L('skóre spánku', 'sleep score'), d.sleep_score], ['Body Battery', d.bb_max && d.bb_min + ' – ' + d.bb_max]]
// kľúče sú uložené v databáze, preto sa neprekladajú
const FEEL = computed(() => ({ Ľahko: L('Ľahko', 'Easy'), Normálne: L('Normálne', 'Normal'), Ťažko: L('Ťažko', 'Hard') }))
const newest = computed(() => s.value.messages.findLast((m) => m.role === 'verdict')?.id)
const unanswered = computed(() => s.value.messages.at(-1)?.role === 'ja')
const open = computed(() => byId.value[openId.value])
const hr = computed(() => open.value?.hr?.v?.length ? open.value.hr : null)
const span = (z) => (z ? z.from + (z.to ? ' – ' + z.to : '+') : '')
const METHOD = computed(() => ({ HR_MAX: L('podľa maximálneho tepu', 'based on maximum heart rate'), HR_RESERVE: L('podľa tepovej rezervy', 'based on heart rate reserve'), LACTATE_THRESHOLD: L('podľa laktátového prahu', 'based on lactate threshold'), CUSTOM: L('vlastné', 'custom') }))
const zones = computed(() => { const z = open.value?.zones ?? [], m = Math.max(...z); return m > 0 ? z.map((x, i) => ({ name: L('Zóna ', 'Zone ') + (i + 1), range: span(s.value.zones?.list[i]), min: Math.round(x / 60) + ' min', w: x / m * 100 + '%' })) : [] })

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
  <div v-if="!s" style="padding: 40px">{{ fail || L('Načítavam…', 'Loading…') }}</div>

  <div v-else-if="!s.connected" class="welcome">
    <div>
      <div class="row" style="font: 700 44px/1 var(--num)"><Logo :size="52" />Grif</div>
      <h1>{{ L('Jeden rozhovor o tvojom zdraví, ktorý nikdy nezačína odznova', 'One conversation about your health that never starts over') }}</h1>
      <div><p>{{ L('Nenahrádza lekára a nestanovuje diagnózy.', 'It doesn’t replace a doctor and doesn’t diagnose.') }}</p><button class="link" style="align-self: flex-start; padding: 0" @click="run('save_setting', { key: 'lang', value: L('en', 'sk') })">{{ L('English', 'Slovensky') }}</button></div>
    </div>
    <form @submit.prevent="connect">
      <h2 class="big" style="font-size: 34px">{{ L('Pripoj svoje hodinky', 'Connect your watch') }}</h2>
      <div>
        <label for="key"><b>{{ L('Osobný kľúč z Garmin Connect', 'Personal key from Garmin Connect') }}</b></label>
        <input id="key" v-model="key" type="password" autocomplete="off" aria-describedby="keyinfo">
        <p id="keyinfo" class="mute">{{ L('Vytvoríš ho v prehliadači na connect.garmin.com/app/settings/personalApiToken. Zvoľ platnosť na rok, Garmin ho ukáže len raz. Uloží sa do kľúčenky tohto počítača a vie dáta len čítať.', 'Create it in your browser at connect.garmin.com/app/settings/personalApiToken. Make it valid for a year; Garmin shows it only once. It is stored in this computer’s keychain and can only read data.') }}</p>
      </div>
      <p v-if="s.claude">{{ L('Claude Code je nainštalovaný. Grif odpovedá cez tvoje predplatné, API kľúč netreba.', 'Claude Code is installed. Grif answers through your subscription, no API key needed.') }}</p>
      <p v-else class="alert">{{ L('Nenašiel som Claude Code. Nainštaluj ho a prihlás sa príkazom claude auth login.', 'Claude Code not found. Install it and sign in with claude auth login.') }}</p>
      <p v-if="fail" class="alert" role="alert">{{ fail }}</p>
      <button class="primary" style="align-self: flex-start; min-height: 48px" :disabled="busy">{{ busy ? L('Overujem kľúč…', 'Checking the key…') : L('Načítať moje dáta', 'Load my data') }}</button>
      <p class="mute small">{{ L('Na stanovisko sa do Claude posielajú tvoje tréningy, spánok, HRV, poznámky a rozhovor. V nastaveniach účtu Claude si vypni používanie rozhovorov na tréning modelov.', 'To write reviews, your workouts, sleep, HRV, notes and conversation are sent to Claude. In your Claude account settings, turn off the use of chats for model training.') }}</p>
    </form>
  </div>

  <div v-else class="app">
    <nav class="spine" :aria-label="L('Posledných 90 dní', 'Last 90 days')">
      <div class="brand"><Logo :size="26" />Grif</div>
      <input v-model="query" type="search" :placeholder="L('Hľadať v dňoch', 'Search days')" :aria-label="L('Hľadať v dňoch', 'Search days')">
      <div class="legend"><span><i style="width: 18px; height: 4px; border-radius: 2px; background: #8FB0F5"></i>{{ L('spánok', 'sleep') }}</span><span><i style="width: 18px; height: 4px; border-radius: 2px; background: #6FD3AE"></i>{{ L('pripravenosť', 'readiness') }}</span><span><i class="dot" style="width: 9px; height: 9px"></i>{{ L('tréning', 'training') }}</span></div>
      <div style="flex: 1; overflow-y: auto; padding: 0 8px 8px; display: flex; flex-direction: column-reverse">
        <div style="display: flex; flex-direction: column">
          <template v-for="(d, i) in shown" :key="d.date">
          <div v-if="!i || month(d.date) !== month(shown[i - 1].date)" class="month">{{ month(d.date) }}</div>
          <button class="dayrow" :aria-current="d.date === (picked ?? today)" @click="go(d)">
            <b>{{ dayShort(d.date) }}</b>
            <span style="min-width: 0"><span class="t">{{ d.topic }}</span><span class="duo"><template v-if="d.sleep_score"><span class="bb"><i :style="{ left: 0, width: d.sleep_score + '%' }"></i></span><span>{{ d.sleep_score }}</span></template><template v-if="d.ready"><span class="bb"><i class="r" :style="{ left: 0, width: d.ready.score + '%' }"></i></span><span>{{ d.ready.score }}</span></template></span></span>
            <span v-if="d.min" class="dot" :style="{ width: 5 + Math.min(d.min, 120) / 11 + 'px', aspectRatio: 1 }"></span>
          </button>
          </template>
          <p v-if="!shown.length" class="legend">{{ L('Nič sa nenašlo.', 'Nothing found.') }}</p>
        </div>
      </div>
      <div class="foot">
        <button :title="syncText" :aria-label="syncText" :disabled="s.status.syncing" @click="run('sync_now')"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" :class="{ spin: s.status.syncing }"><path d="M20 11a8 8 0 0 0-14.3-4L4 9M4 4v5h5M4 13a8 8 0 0 0 14.3 4L20 15M20 20v-5h-5" /></svg></button>
        <button :title="dark ? L('Svetlý režim', 'Light mode') : L('Tmavý režim', 'Dark mode')" :aria-label="dark ? L('Svetlý režim', 'Light mode') : L('Tmavý režim', 'Dark mode')" @click="dark = !dark"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><template v-if="dark"><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></template><path v-else d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z" /></svg></button>
        <button :title="L('Nastavenia', 'Settings')" :aria-label="L('Nastavenia', 'Settings')" :aria-pressed="setup" @click="setup = !setup"><svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 7h9M17 7h3M4 17h3M11 17h9" /><circle cx="15" cy="7" r="2" /><circle cx="9" cy="17" r="2" /></svg></button>
      </div>
    </nav>

    <main v-if="setup"><Settings :s="s" @changed="refresh" @close="setup = false" /></main>
    <main v-else>
      <header><h1>{{ long(picked ?? today) }}</h1><div><button class="mute" :aria-expanded="panel" @click="panel = !panel">{{ panel ? L('Skryť prehľad', 'Hide overview') : L('Zobraziť prehľad', 'Show overview') }}</button></div></header>
      <div id="chat" class="chat">
        <div class="col">
          <button v-if="day" class="ghost" style="align-self: flex-start" @click="go(dayOf(today))">{{ L('‹ Späť na celý rozhovor', '‹ Back to the whole conversation') }}</button>
          <p v-if="!s.messages.length && !s.status.syncing && !s.status.thinking" class="mute">{{ L('Po každom novom tréningu ti sem napíšem stanovisko. Dovtedy mi napíš, na čo trénuješ a čo ťa bolí, nech viem, s kým mám do činenia.', 'After every new workout I’ll write my review here. Until then, tell me what you’re training for and what hurts, so I know who I’m dealing with.') }}</p>
          <template v-for="g in feed" :key="g.date">
            <h2 :id="'den-' + g.date">{{ g.date === today ? L('Dnes', 'Today') : long(g.date) }}</h2>
            <p v-if="day || g.date === today" class="stats"><template v-for="[n, v] in body(dayOf(g.date))" :key="n"><span v-if="v"><span class="mute">{{ n }}</span> <span class="num">{{ v }}</span></span></template></p>
            <p v-if="(day || g.date === today) && !dayOf(g.date).acts.length" class="mute">{{ day ? L('V tento deň si netrénoval.', 'You didn’t train on this day.') : L('Dnes zatiaľ bez tréningu.', 'No workout yet today.') }}</p>
            <template v-for="m in g.items" :key="m.id">
              <section v-if="m.role === 'verdict' && m.a" class="card" :class="{ new: m.id === newest }" :aria-label="L('Tréning: ', 'Workout: ') + (m.a.verdict ?? type(m.a))">
                <div><span class="small mute">{{ day ? L('Tréning', 'Workout') : L('Nový tréning', 'New workout') }}, {{ short(m.a.start) }} {{ L('o', 'at') }} {{ m.a.start.slice(11, 16) }}</span>
                  <div class="stats"><b>{{ type(m.a) }}</b><span v-for="x in stats(m.a)" :key="x" class="num">{{ x }}</span></div></div>
                <button v-if="!m.a.verdict" class="primary" style="align-self: flex-start" :disabled="judging[m.a.id] || s.status.thinking" @click="judge(m.a.id)">{{ judging[m.a.id] ? L('Hodnotím…', 'Reviewing…') : L('Vyžiadať stanovisko', 'Ask for a review') }}</button>
                <template v-else>
                <div><h3 class="big">{{ m.a.verdict }}</h3><p class="pre" style="margin-top: 6px">{{ m.a.why }}</p></div>
                <div v-if="m.a.compare?.length" class="ranges">
                  <div v-for="r in ranges(m.a)" :key="r.name" class="range"><span>{{ r.name }}</span><span class="num">{{ r.value }}</span><span class="track" aria-hidden="true"><i :style="{ left: r.l, width: r.w }"></i><u :style="{ left: r.x }"></u></span><span class="small mute">{{ r.usual }}</span></div>
                  <span class="small mute">{{ L('Modrý pás a čísla vpravo sú tvoje bežné rozmedzie.', 'The blue band and the numbers on the right are your usual range.') }}</span>
                </div>
                <p class="pre"><b>{{ L('Čo z toho plynie.', 'What this means.') }}</b> {{ m.a.next }}</p>
                </template>
                <div class="row">
                  <template v-if="m.a.feel"><span class="mute">{{ L('Tvoj pocit', 'How it felt') }}: {{ FEEL[m.a.feel]?.toLowerCase() }}</span></template>
                  <template v-else><span>{{ L('Ako si sa cítil?', 'How did it feel?') }}</span><button v-for="(n, f) in FEEL" :key="f" class="ghost" :disabled="busy" @click="talk('feel', { id: m.a.id, feel: f })">{{ n }}</button></template>
                  <button class="link" style="margin-left: auto" @click="show(m.a.id)">{{ L('Otvoriť rozbor', 'Open details') }}</button>
                </div>
              </section>
              <p v-else-if="m.role === 'ja'" class="me pre">{{ m.text }}</p>
              <p v-else class="grif pre">{{ m.text }}</p>
            </template>
          </template>
          <p v-if="s.status.thinking" role="status" class="mute">{{ L('Grif hodnotí tréning…', 'Grif is reviewing the workout…') }}</p>
          <p v-else-if="busy" role="status" class="mute">{{ L('Grif píše…', 'Grif is writing…') }}</p>
          <p v-if="fail || s.status.error" class="alert" role="alert"><span>{{ fail || s.status.error }}</span><button v-if="unanswered && !busy" class="ghost" @click="talk('retry')">{{ L('Skúsiť znova', 'Try again') }}</button></p>
        </div>
      </div>
      <div class="composerwrap"><div class="composer">
        <form @submit.prevent="send"><input v-model="draft" :aria-label="L('Správa pre Grifa', 'Message to Grif')" :placeholder="L('Napíš, ako sa cítiš, alebo sa opýtaj', 'Say how you feel or ask a question')" autocomplete="off"><button class="primary" :disabled="busy || !draft.trim()">{{ L('Poslať', 'Send') }}</button></form>
        <p class="small mute">{{ L('Grif nie je lekár. Pri bolesti na hrudi, dýchavičnosti alebo mdlobách volaj 155.', 'Grif is not a doctor. For chest pain, shortness of breath or fainting, call 112 or your local emergency number.') }}</p>
      </div>
      </div>
    </main>

    <aside v-if="panel" :aria-label="L('Prehľad', 'Overview')">
      <div class="tabs" role="tablist"><button v-for="[id, n] in [...(open ? [['run', L('Tréning', 'Workout')]] : []), ['body', L('Telo', 'Body')], ['plan', L('Plán', 'Plan')], ['memory', L('Pamäť', 'Memory')]]" :key="id" role="tab" :aria-selected="tab === id" @click="tab = id">{{ n }}</button></div>
      <div class="pane">
        <template v-if="tab === 'run' && open">
          <div><h2 class="big">{{ open.verdict ?? type(open) }}</h2><p class="mute">{{ [type(open), L(long(open.start).toLowerCase(), long(open.start)), ...stats(open)].join(', ') }}</p></div>
          <p v-if="open.why && !dayOf(open.start.slice(0, 10))" class="pre">{{ open.why }}</p>
          <Route v-if="open.route" :id="open.id" />
          <div v-if="hr"><div class="head"><span>{{ hr.unit === 'km' ? L('Tep na ', 'Heart rate at km ') + ((hrAt ?? hr.v.length - 1) + 1) + L('. kilometri', '') : L('Tep do ', 'Heart rate up to minute ') + ((hrAt ?? hr.v.length - 1) + 1) * 5 + L('. minúty', '') }}</span><span class="num">{{ hr.v[hrAt ?? hr.v.length - 1] }}</span><span class="small mute">{{ L('najvyšší ', 'highest ') }}{{ Math.round(open.max_hr) }}</span></div><Plot tall :v="hr.v" :on="hrAt ?? hr.v.length - 1" color="var(--load)" :label="L('Priebeh tepu', 'Heart rate chart')" @hover="hrAt = $event" /></div>
          <p v-else-if="open.hr?.err" class="small mute">{{ L('Priebeh tepu sa nepodarilo načítať', 'Couldn’t load the heart rate chart') }}: {{ open.hr.err }}</p>
          <div v-if="laps(open).length"><h3>{{ L('Po kilometroch', 'By kilometre') }}</h3>
            <table class="laps"><thead><tr><th>km</th><th>{{ L('tempo', 'pace') }}</th><th></th><th>{{ L('tep', 'HR') }}</th><th v-if="laps(open)[0].cad">{{ L('kad.', 'cad.') }}</th><th>{{ L('výška', 'climb') }}</th></tr></thead>
              <tbody><tr v-for="(l, i) in laps(open)" :key="i"><th scope="row">{{ l.km }}</th><td><b>{{ l.pace }}</b></td><td class="bar" aria-hidden="true"><i :style="{ width: l.w }"></i></td><td>{{ l.hr }}</td><td v-if="laps(open)[0].cad">{{ l.cad }}</td><td>{{ l.up }}</td></tr></tbody></table></div>
          <div v-for="g in groups(open)" :key="g.name"><h3>{{ g.name }}</h3><dl class="facts"><template v-for="[k, v] in g.items" :key="k"><dt>{{ k }}</dt><dd>{{ v }}</dd></template></dl></div>
          <div v-if="zones.length" style="display: grid; gap: 10px"><h3>{{ L('Čas v tepových zónach', 'Time in heart rate zones') }}</h3><div v-for="z in zones" :key="z.name" class="zone"><span>{{ z.name }}<br v-if="z.range"><span class="small mute">{{ z.range }}</span></span><span><i :style="{ width: z.w }"></i></span><span>{{ z.min }}</span></div></div>
          <p v-if="open.next && !dayOf(open.start.slice(0, 10))" class="pre"><b>{{ L('Čo z toho plynie.', 'What this means.') }}</b> {{ open.next }}</p>
          <button class="ghost" style="align-self: flex-start" :disabled="judging[open.id] || s.status.thinking" @click="judge(open.id)">{{ judging[open.id] ? L('Hodnotím…', 'Reviewing…') : open.verdict ? L('Vyhodnotiť znova', 'Review again') : L('Vyžiadať stanovisko', 'Ask for a review') }}</button>
        </template>
        <template v-else-if="tab === 'body'">
          <h2 class="big">{{ long(last14[at].date) }}</h2>
          <div v-if="last14[at].ready"><div class="head"><span>{{ L('Pripravenosť na tréning', 'Training readiness') }}</span><span class="num">{{ last14[at].ready.score }}</span><span class="small mute">{{ level(last14[at].ready.score) }}</span></div>
            <div style="display: grid; gap: 4px; margin-top: 8px"><div v-for="p in last14[at].ready.parts" :key="p.name" class="part"><span>{{ p.name }}</span><span class="pbar"><i :style="{ width: p.v + '%' }"></i></span><span>{{ p.v }}</span></div></div>
            <p class="small mute" style="margin-top: 6px">{{ L('Odhad Grifa oproti tvojmu bežnému stavu, nie číslo z hodiniek. Chorobu ani bolesť nepozná.', 'Grif’s estimate against your usual state, not a number from the watch. It knows nothing about illness or pain.') }}</p></div>
          <div v-for="c in charts" :key="c.name"><div class="head"><span>{{ c.name }}</span><span class="num">{{ c.value }}</span><span class="small mute">{{ c.usual }}</span></div><Plot :v="c.v" :on="at" :band="c.band" :bars="c.bars" :color="c.color" :label="c.label" @hover="hover = $event" />
            <template v-if="c.stages?.length"><div class="stages" aria-hidden="true"><i v-for="x in c.stages" :key="x.name" :style="{ flex: x.v, background: x.color }"></i></div>
              <div class="stagekey small"><span v-for="x in c.stages" :key="x.name"><i :style="{ background: x.color }"></i>{{ x.name }} {{ x.text }}</span></div></template></div>
          <div class="head small mute" style="margin-top: -12px"><span>{{ short(last14[0].date) }}</span><span class="small">{{ last14[13].date === today ? L('Dnes', 'Today') : short(last14[13].date) }}</span></div>
          <div v-if="s.zones"><h3>{{ L('Moje tepové zóny', 'My heart rate zones') }}</h3><p class="mute small">{{ s.zones.running ? L('Bežecké', 'Running') : L('Všeobecné', 'General') }} {{ L('zóny z Garminu', 'zones from Garmin') }}{{ METHOD[s.zones.method] ? ', ' + METHOD[s.zones.method] : '' }}.</p>
            <dl class="facts"><template v-for="(z, i) in s.zones.list" :key="i"><dt><i class="zdot" :style="{ opacity: .25 + i * .18 }"></i>{{ L('Zóna', 'Zone') }} {{ i + 1 }}, {{ L(['rozcvička', 'ľahko', 'aeróbne', 'prah', 'maximum'], ['warm-up', 'easy', 'aerobic', 'threshold', 'maximum'])[i] }}</dt><dd>{{ span(z) }}</dd></template>
              <template v-for="[n, v] in [[L('Maximálny tep', 'Maximum heart rate'), s.zones.max], [L('Laktátový prah', 'Lactate threshold'), s.zones.threshold], [L('Pokojový tep pre výpočet', 'Resting heart rate used'), s.zones.rest]]" :key="n"><template v-if="v"><dt>{{ n }}</dt><dd>{{ v }}</dd></template></template></dl></div>
        </template>
        <template v-else-if="tab === 'plan'">
          <div><h2 class="big">{{ L('Cieľ a plán', 'Goal and plan') }}</h2><p class="mute">{{ L('Napíš vlastnými slovami, na čo trénuješ a čo máš tento týždeň v pláne. Podľa toho hodnotím každý tréning.', 'In your own words, write what you’re training for and what’s planned this week. I judge every workout by it.') }}</p></div>
          <textarea v-model="plan" :aria-label="L('Cieľ a plán', 'Goal and plan')" :placeholder="L('Cieľ: polmaratón 11. apríla pod 1:45\n\nUtorok: intervaly 6 × 800 m\nŠtvrtok: voľný beh 8 km, tep do 140\nNedeľa: dlhý beh 18 km', 'Goal: half marathon on 11 April under 1:45\n\nTuesday: intervals 6 × 800 m\nThursday: easy run 8 km, heart rate below 140\nSunday: long run 18 km')" @input="planSaved = false"></textarea>
          <button class="primary" style="align-self: flex-start" :disabled="planSaved" @click="savePlan">{{ planSaved ? L('Uložené', 'Saved') : L('Uložiť plán', 'Save plan') }}</button>
          <div><h3>{{ L('Tvoje tréningy z Garminu', 'Your workouts from Garmin') }}</h3><p class="mute small" style="margin: 4px 0 8px">{{ L('Kalendár s naplánovanými tréningami osobný kľúč čítať nesmie. Toto sú tréningy, ktoré si za posledných 90 dní spustil na hodinkách.', 'The personal key isn’t allowed to read the calendar of planned workouts. These are the workouts you started on your watch in the last 90 days.') }}</p>
            <div class="list"><div v-for="w in s.workouts" :key="w.name" class="fact"><span>{{ w.name }}<br><span class="small">{{ w.steps.join(', ') }}</span><br><span class="small mute">{{ L('naposledy', 'last') }} {{ short(w.last) }}, {{ L('spolu', 'total') }} {{ w.count }}×</span></span></div></div>
            <p v-if="!s.workouts.length" class="mute">{{ L('Zatiaľ som žiadny nenašiel.', 'I haven’t found any yet.') }}</p></div>
          <button class="ghost" style="align-self: flex-start" :disabled="busy" @click="talk('send', { text: L('Navrhni mi ďalší tréning.', 'Suggest my next workout.') })">{{ L('Navrhni mi ďalší tréning', 'Suggest my next workout') }}</button>
        </template>
        <template v-else>
          <div><h2 class="big">{{ L('Čo si o tebe pamätám', 'What I remember about you') }}</h2><p class="mute">{{ L('Dôležité veci si zapíšem z rozhovoru sám. Čokoľvek môžeš zmazať.', 'I note down important things from our conversation myself. You can delete any of them.') }}</p></div>
          <form class="row" @submit.prevent="addFact"><input v-model="fact" :aria-label="L('Nová poznámka', 'New note')" :placeholder="L('Napríklad: ľavé lýtko ma bolí po kopcoch', 'For example: my left calf hurts after hills')" style="flex: 1; min-width: 0; height: 44px; padding: 0 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--paper)"><button class="primary">{{ L('Pridať', 'Add') }}</button></form>
          <div class="list"><div v-for="f in s.facts" :key="f.id" class="fact"><span>{{ f.text }}<br><span class="small mute">{{ short(f.created) }}</span></span><button class="link small" @click="run('forget', { id: f.id })">{{ L('Zabudnúť', 'Forget') }}</button></div></div>
        </template>
      </div>
    </aside>
  </div>
</template>
