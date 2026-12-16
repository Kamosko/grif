<script setup>
import { computed, onMounted, reactive, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { L, lang } from './lang.js'

const p = defineProps({ s: Object })
const emit = defineEmits(['changed', 'close'])
const me = reactive({ name: '', sex: 'muz', birth: '', height: '', weight: '', note: '', ...p.s.settings.profile })
const acc = ref(null), note = ref(''), fail = ref(''), test = ref(''), testing = ref(false), sure = ref(false), busy = ref(false)
const keys = reactive({ garmin: '', anthropic: '', openai: '' })
const AI = computed(() => [['claude', L('Claude, predplatné', 'Claude, subscription'), L('Cez Claude Code v tomto počítači.', 'Through Claude Code on this computer.')], ['codex', L('ChatGPT, predplatné', 'ChatGPT, subscription'), L('Cez Codex v tomto počítači.', 'Through Codex on this computer.')], ['claude_key', L('Claude, API kľúč', 'Claude, API key'), L('Platíš podľa spotreby, limit predplatného sa nemíňa.', 'You pay for what you use; your subscription limit stays untouched.')], ['openai_key', L('OpenAI, API kľúč', 'OpenAI, API key'), L('Platíš podľa spotreby, limit predplatného sa nemíňa.', 'You pay for what you use; your subscription limit stays untouched.')]])
const VOICE = computed(() => [['prisny', L('Prísny', 'Strict'), L('Povie na rovinu, čo si pokazil.', 'Tells you straight what you got wrong.')], ['vecny', L('Vecný', 'Matter-of-fact'), L('Pokojne vysvetlí, čo ukazujú dáta.', 'Calmly explains what the data shows.')], ['povzbudivy', L('Povzbudivý', 'Encouraging'), L('Najprv ocení, potom poradí.', 'Gives credit first, then advice.')]])
const load = async () => { acc.value = await invoke('accounts').catch(() => ({})) }
onMounted(load)

async function call(cmd, args, ok) {
  fail.value = note.value = ''; busy.value = true
  try { await invoke(cmd, args); note.value = ok; emit('changed'); return true } catch (e) { fail.value = String(e); return false } finally { busy.value = false }
}
const set = (key, value) => { test.value = ''; return call('save_setting', { key, value }, L('Uložené.', 'Saved.')) }
const saveMe = () => set('profile', JSON.stringify(Object.fromEntries(Object.entries(me).map(([k, v]) => [k, String(v)]))))
async function secret(name, value) { if (await call('save_secret', { name, value }, value ? L('Kľúč je uložený v kľúčenke.', 'The key is saved in the keychain.') : L('Kľúč je zmazaný.', 'The key is deleted.'))) keys[name] = '' }
async function garmin() { if (await call('connect', { key: keys.garmin }, L('Nový kľúč funguje a je uložený.', 'The new key works and is saved.'))) keys.garmin = '' }
async function tryAi() {
  testing.value = true; test.value = fail.value = ''
  try { test.value = await invoke('test_ai') } catch (e) { fail.value = String(e) } finally { testing.value = false }
}
const state = (id) => {
  const a = acc.value
  if (id === 'claude_key') return p.s.settings.anthropic ? L('kľúč uložený', 'key saved') : L('chýba kľúč', 'key missing')
  if (id === 'openai_key') return p.s.settings.openai ? L('kľúč uložený', 'key saved') : L('chýba kľúč', 'key missing')
  if (!a) return L('overujem…', 'checking…')
  const x = a[id] ?? {}
  return !x.installed ? L('nenainštalované', 'not installed') : !x.login ? L('treba sa prihlásiť', 'sign-in needed') : L('prihlásené', 'signed in') + (x.plan ? L(', plán ', ', plan ') + x.plan : '')
}
</script>
<template>
  <div class="settings">
    <div class="sethead"><h1 class="big">{{ L('Nastavenia', 'Settings') }}</h1><button class="ghost" @click="emit('close')">{{ L('Hotovo', 'Done') }}</button></div>
    <p v-if="fail" class="alert" role="alert">{{ fail }}</p>
    <p v-else class="small mute" role="status" style="min-height: 21px">{{ note }}</p>

    <section>
      <h2>{{ L('Jazyk', 'Language') }}</h2>
      <select :value="lang" style="align-self: flex-start" :aria-label="L('Jazyk', 'Language')" @change="call('save_setting', { key: 'lang', value: $event.target.value }, '')"><option value="sk">Slovenčina</option><option value="en">English</option></select>
      <p class="mute small">{{ L('Platí pre okno aj nové odpovede Grifa. Staršie správy a poznámky ostanú tak, ako boli napísané.', 'Applies to the window and to Grif’s new answers. Older messages and notes stay as they were written.') }}</p>
    </section>

    <section>
      <h2>{{ L('Profil', 'Profile') }}</h2><p class="mute small">{{ L('Všetko je dobrovoľné. Grif to používa pri hodnotení a návrhoch.', 'Everything is optional. Grif uses it for reviews and suggestions.') }}</p>
      <div class="grid" @change="saveMe">
        <label>{{ L('Ako ťa mám volať', 'What should I call you') }}<input v-model="me.name" autocomplete="off"></label>
        <label v-if="lang === 'sk'">Oslovovať ťa ako<select v-model="me.sex"><option value="muz">{{ L('muža', 'a man') }}</option><option value="zena">{{ L('ženu', 'a woman') }}</option></select></label>
        <label>{{ L('Rok narodenia', 'Year of birth') }}<input v-model="me.birth" type="number" min="1920" max="2020" :placeholder="L('napríklad 1990', 'for example 1990')"></label>
        <label>{{ L('Výška v cm', 'Height in cm') }}<input v-model="me.height" type="number" min="100" max="230"></label>
        <label>{{ L('Váha v kg', 'Weight in kg') }}<input v-model="me.weight" type="number" min="30" max="250" step="0.1"></label>
        <label class="wide">{{ L('Čo by mal Grif vedieť', 'What Grif should know') }}<textarea v-model="me.note" rows="3" :placeholder="L('Napríklad: behám tretí rok, v stredu hrávam futbal, po kolene som mal operáciu', 'For example: third year of running, football on Wednesdays, I’ve had knee surgery')"></textarea></label>
      </div>
    </section>

    <section>
      <h2>Garmin</h2><p class="mute small">{{ L('Pripojený osobným kľúčom, len na čítanie. Nový kľúč vytvoríš na connect.garmin.com/app/settings/personalApiToken.', 'Connected with a personal key, read only. Create a new key at connect.garmin.com/app/settings/personalApiToken.') }}</p>
      <form class="row" @submit.prevent="garmin"><input v-model="keys.garmin" type="password" autocomplete="off" :aria-label="L('Nový kľúč z Garminu', 'New key from Garmin')" :placeholder="L('Nový kľúč', 'New key')"><button class="ghost" :disabled="busy || !keys.garmin">{{ L('Vymeniť kľúč', 'Replace key') }}</button></form>
      <div class="row"><button v-if="!sure" class="link" @click="sure = true">{{ L('Odpojiť Garmin', 'Disconnect Garmin') }}</button><template v-else><span>{{ L('Stiahnuté dáta ostanú, nové prestanú chodiť.', 'Downloaded data stays, new data stops coming.') }}</span><button class="ghost" :disabled="busy" @click="call('disconnect', {}, L('Garmin je odpojený.', 'Garmin is disconnected.'))">{{ L('Naozaj odpojiť', 'Yes, disconnect') }}</button><button class="link" @click="sure = false">{{ L('Zrušiť', 'Cancel') }}</button></template></div>
    </section>

    <section>
      <h2>{{ L('Kto odpovedá za Grifa', 'Who answers for Grif') }}</h2>
      <div class="cards"><label v-for="[id, n, d] in AI" :key="id" class="opt" :class="{ on: s.settings.ai === id }"><input type="radio" name="ai" :checked="s.settings.ai === id" @change="set('ai', id)"><span><b>{{ n }}</b><br><span class="small mute">{{ d }}</span><br><span class="small">{{ state(id) }}</span></span></label></div>
      <p v-if="s.settings.ai === 'claude' && acc?.claude && !acc.claude.login" class="small">{{ L('Prihlásiš sa v Termináli príkazom', 'Sign in from a terminal with') }} <code>claude auth login</code>. <button class="link" @click="load">{{ L('Overiť znova', 'Check again') }}</button></p>
      <p v-if="s.settings.ai === 'codex' && acc?.codex && !acc.codex.login" class="small">{{ L('Prihlásiš sa v Termináli príkazom', 'Sign in from a terminal with') }} <code>codex login</code>. <button class="link" @click="load">{{ L('Overiť znova', 'Check again') }}</button></p>
      <template v-for="[ai, name, label] in [['claude_key', 'anthropic', L('Claude API kľúč', 'Claude API key')], ['openai_key', 'openai', L('OpenAI API kľúč', 'OpenAI API key')]]" :key="name">
        <form v-if="s.settings.ai === ai" class="row" @submit.prevent="secret(name, keys[name])"><input v-model="keys[name]" type="password" autocomplete="off" :aria-label="label" :placeholder="s.settings[name] ? L('Kľúč je uložený, sem vlož nový', 'A key is saved, paste a new one here') : label"><button class="ghost" :disabled="busy || !keys[name]">{{ L('Uložiť kľúč', 'Save key') }}</button><button v-if="s.settings[name]" type="button" class="link" @click="secret(name, '')">{{ L('Zmazať', 'Delete') }}</button></form>
      </template>
      <label v-if="s.settings.ai.startsWith('claude')" class="model">Model<select :value="s.settings.model" @change="set('model', $event.target.value)"><option value="">{{ L('Predvolený podľa Claude Code', 'Claude Code default') }}</option><option value="opus">Opus</option><option value="sonnet">Sonnet</option><option value="haiku">{{ L('Haiku, najúspornejší', 'Haiku, the most economical') }}</option></select></label>
      <div class="row"><button class="ghost" :disabled="testing" @click="tryAi">{{ testing ? L('Skúšam…', 'Testing…') : L('Vyskúšať spojenie', 'Test the connection') }}</button><span v-if="test" role="status">{{ test }}</span></div>
    </section>

    <section>
      <h2>{{ L('Ako má Grif odpovedať', 'How Grif should answer') }}</h2>
      <div class="cards three"><label v-for="[id, n, d] in VOICE" :key="id" class="opt" :class="{ on: s.settings.voice === id }"><input type="radio" name="voice" :checked="s.settings.voice === id" @change="set('voice', id)"><span><b>{{ n }}</b><br><span class="small mute">{{ d }}</span></span></label></div>
      <label class="model">{{ L('Vlastné pokyny', 'Your own instructions') }}<textarea :value="s.settings.style" rows="3" maxlength="1000" :placeholder="L('Napríklad: buď tvrdší, keď vynechám tréning. Neopakuj mi stále spánok. Píš kratšie.', 'For example: be tougher when I skip a workout. Stop repeating my sleep. Write shorter.')" @change="set('style', $event.target.value)"></textarea></label>
      <p class="mute small">{{ L('Platí pre nové odpovede. Pri bolesti, chorobe a únave ťa brzdí pri každom nastavení.', 'Applies to new answers. With pain, illness or fatigue, every setting holds you back.') }}</p>
    </section>
  </div>
</template>
