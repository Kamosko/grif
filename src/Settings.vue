<script setup>
import { onMounted, reactive, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

const p = defineProps({ s: Object })
const emit = defineEmits(['changed', 'close'])
const me = reactive({ name: '', sex: 'muz', birth: '', height: '', weight: '', note: '', ...p.s.settings.profile })
const acc = ref(null), note = ref(''), fail = ref(''), test = ref(''), testing = ref(false), sure = ref(false), busy = ref(false)
const keys = reactive({ garmin: '', anthropic: '', openai: '' })
const AI = [['claude', 'Claude, predplatné', 'Cez Claude Code v tomto počítači.'], ['codex', 'ChatGPT, predplatné', 'Cez Codex v tomto počítači.'], ['claude_key', 'Claude, API kľúč', 'Platíš podľa spotreby, limit predplatného sa nemíňa.'], ['openai_key', 'OpenAI, API kľúč', 'Platíš podľa spotreby, limit predplatného sa nemíňa.']]
const VOICE = [['prisny', 'Prísny', 'Povie na rovinu, čo si pokazil.'], ['vecny', 'Vecný', 'Pokojne vysvetlí, čo ukazujú dáta.'], ['povzbudivy', 'Povzbudivý', 'Najprv ocení, potom poradí.']]
const load = async () => { acc.value = await invoke('accounts').catch(() => ({})) }
onMounted(load)

async function call(cmd, args, ok) {
  fail.value = note.value = ''; busy.value = true
  try { await invoke(cmd, args); note.value = ok; emit('changed'); return true } catch (e) { fail.value = String(e); return false } finally { busy.value = false }
}
const set = (key, value) => { test.value = ''; return call('save_setting', { key, value }, 'Uložené.') }
const saveMe = () => set('profile', JSON.stringify(Object.fromEntries(Object.entries(me).map(([k, v]) => [k, String(v)]))))
async function secret(name, value) { if (await call('save_secret', { name, value }, value ? 'Kľúč je uložený v kľúčenke.' : 'Kľúč je zmazaný.')) keys[name] = '' }
async function garmin() { if (await call('connect', { key: keys.garmin }, 'Nový kľúč funguje a je uložený.')) keys.garmin = '' }
async function tryAi() {
  testing.value = true; test.value = fail.value = ''
  try { test.value = await invoke('test_ai') } catch (e) { fail.value = String(e) } finally { testing.value = false }
}
const state = (id) => {
  const a = acc.value
  if (id === 'claude_key') return p.s.settings.anthropic ? 'kľúč uložený' : 'chýba kľúč'
  if (id === 'openai_key') return p.s.settings.openai ? 'kľúč uložený' : 'chýba kľúč'
  if (!a) return 'overujem…'
  const x = a[id] ?? {}
  return !x.installed ? 'nenainštalované' : !x.login ? 'treba sa prihlásiť' : 'prihlásené' + (x.plan ? ', plán ' + x.plan : '')
}
</script>
<template>
  <div class="settings">
    <div class="sethead"><h1 class="big">Nastavenia</h1><button class="ghost" @click="emit('close')">Hotovo</button></div>
    <p v-if="fail" class="alert" role="alert">{{ fail }}</p>
    <p v-else class="small mute" role="status" style="min-height: 21px">{{ note }}</p>

    <section>
      <h2>Profil</h2><p class="mute small">Všetko je dobrovoľné. Grif to používa pri hodnotení a návrhoch.</p>
      <div class="grid" @change="saveMe">
        <label>Ako ťa mám volať<input v-model="me.name" autocomplete="off"></label>
        <label>Oslovovať ťa ako<select v-model="me.sex"><option value="muz">muža</option><option value="zena">ženu</option></select></label>
        <label>Rok narodenia<input v-model="me.birth" type="number" min="1920" max="2020" placeholder="napríklad 1990"></label>
        <label>Výška v cm<input v-model="me.height" type="number" min="100" max="230"></label>
        <label>Váha v kg<input v-model="me.weight" type="number" min="30" max="250" step="0.1"></label>
        <label class="wide">Čo by mal Grif vedieť<textarea v-model="me.note" rows="3" placeholder="Napríklad: behám tretí rok, v stredu hrávam futbal, po kolene som mal operáciu"></textarea></label>
      </div>
    </section>

    <section>
      <h2>Garmin</h2><p class="mute small">Pripojený osobným kľúčom, len na čítanie. Nový kľúč vytvoríš na connect.garmin.com/app/settings/personalApiToken.</p>
      <form class="row" @submit.prevent="garmin"><input v-model="keys.garmin" type="password" autocomplete="off" aria-label="Nový kľúč z Garminu" placeholder="Nový kľúč"><button class="ghost" :disabled="busy || !keys.garmin">Vymeniť kľúč</button></form>
      <div class="row"><button v-if="!sure" class="link" @click="sure = true">Odpojiť Garmin</button><template v-else><span>Stiahnuté dáta ostanú, nové prestanú chodiť.</span><button class="ghost" :disabled="busy" @click="call('disconnect', {}, 'Garmin je odpojený.')">Naozaj odpojiť</button><button class="link" @click="sure = false">Zrušiť</button></template></div>
    </section>

    <section>
      <h2>Kto odpovedá za Grifa</h2>
      <div class="cards"><label v-for="[id, n, d] in AI" :key="id" class="opt" :class="{ on: s.settings.ai === id }"><input type="radio" name="ai" :checked="s.settings.ai === id" @change="set('ai', id)"><span><b>{{ n }}</b><br><span class="small mute">{{ d }}</span><br><span class="small">{{ state(id) }}</span></span></label></div>
      <p v-if="s.settings.ai === 'claude' && acc?.claude && !acc.claude.login" class="small">Prihlásiš sa v Termináli príkazom <code>claude auth login</code>. <button class="link" @click="load">Overiť znova</button></p>
      <p v-if="s.settings.ai === 'codex' && acc?.codex && !acc.codex.login" class="small">Prihlásiš sa v Termináli príkazom <code>codex login</code>. <button class="link" @click="load">Overiť znova</button></p>
      <template v-for="[ai, name, label] in [['claude_key', 'anthropic', 'Claude API kľúč'], ['openai_key', 'openai', 'OpenAI API kľúč']]" :key="name">
        <form v-if="s.settings.ai === ai" class="row" @submit.prevent="secret(name, keys[name])"><input v-model="keys[name]" type="password" autocomplete="off" :aria-label="label" :placeholder="s.settings[name] ? 'Kľúč je uložený, sem vlož nový' : label"><button class="ghost" :disabled="busy || !keys[name]">Uložiť kľúč</button><button v-if="s.settings[name]" type="button" class="link" @click="secret(name, '')">Zmazať</button></form>
      </template>
      <label v-if="s.settings.ai.startsWith('claude')" class="model">Model<select :value="s.settings.model" @change="set('model', $event.target.value)"><option value="">Predvolený podľa Claude Code</option><option value="opus">Opus</option><option value="sonnet">Sonnet</option><option value="haiku">Haiku, najúspornejší</option></select></label>
      <div class="row"><button class="ghost" :disabled="testing" @click="tryAi">{{ testing ? 'Skúšam…' : 'Vyskúšať spojenie' }}</button><span v-if="test" role="status">{{ test }}</span></div>
    </section>

    <section>
      <h2>Ako má Grif odpovedať</h2>
      <div class="cards three"><label v-for="[id, n, d] in VOICE" :key="id" class="opt" :class="{ on: s.settings.voice === id }"><input type="radio" name="voice" :checked="s.settings.voice === id" @change="set('voice', id)"><span><b>{{ n }}</b><br><span class="small mute">{{ d }}</span></span></label></div>
      <label class="model">Vlastné pokyny<textarea :value="s.settings.style" rows="3" maxlength="1000" placeholder="Napríklad: buď tvrdší, keď vynechám tréning. Neopakuj mi stále spánok. Píš kratšie." @change="set('style', $event.target.value)"></textarea></label>
      <p class="mute small">Platí pre nové odpovede. Pri bolesti, chorobe a únave ťa brzdí pri každom nastavení.</p>
    </section>
  </div>
</template>
