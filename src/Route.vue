<script setup>
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { L } from './lang.js'

const p = defineProps({ id: Number })
const W = 352, H = 260, PAD = 24
const pts = ref([]), tiles = ref({})
// svetové súradnice Web Mercator v pixeloch pri danom priblížení
const px = ([lat, lon], z) => { const n = 256 * 2 ** z, s = Math.sin(lat * Math.PI / 180); return [(lon + 180) / 360 * n, (0.5 - Math.log((1 + s) / (1 - s)) / (4 * Math.PI)) * n] }
const box = (z) => { const q = pts.value.map((x) => px(x, z)), X = q.map((a) => a[0]), Y = q.map((a) => a[1]); return { q, x: Math.min(...X), y: Math.min(...Y), w: Math.max(...X) - Math.min(...X), h: Math.max(...Y) - Math.min(...Y) } }
const map = computed(() => {
  if (pts.value.length < 2) return null
  let z = 17, b = box(z)
  while (z > 3 && (b.w > W - 2 * PAD || b.h > H - 2 * PAD)) b = box(--z)
  const ox = b.x + b.w / 2 - W / 2, oy = b.y + b.h / 2 - H / 2, t = []
  for (let x = Math.floor(ox / 256); x * 256 < ox + W; x++) for (let y = Math.floor(oy / 256); y * 256 < oy + H; y++) t.push({ key: z + '/' + x + '/' + y, z, x, y, left: x * 256 - ox, top: y * 256 - oy })
  const q = b.q.map(([x, y]) => [x - ox, y - oy])
  return { t, path: q.map(([x, y]) => x.toFixed(1) + ',' + y.toFixed(1)).join(' '), a: q[0], b: q.at(-1) }
})
watch(() => p.id, async (id) => {
  pts.value = []
  const r = await invoke('route', { id }).catch(() => [])
  if (id === p.id) pts.value = r
}, { immediate: true })
// bez podkladu ostane aspoň tvar trasy
watch(map, (m) => m?.t.forEach(({ key, z, x, y }) => { if (!tiles.value[key]) invoke('tile', { z, x, y }).then((d) => { tiles.value[key] = d }, () => {}) }))
</script>
<template>
  <figure v-if="map" class="route">
    <svg :viewBox="`0 0 ${W} ${H}`" role="img" :aria-label="L('Mapa trasy', 'Route map')">
      <g><template v-for="t in map.t" :key="t.key"><image v-if="tiles[t.key]" :href="tiles[t.key]" :x="t.left" :y="t.top" width="256.5" height="256.5" /></template></g>
      <polyline :points="map.path" fill="none" stroke="#fff" stroke-width="6" stroke-linejoin="round" stroke-linecap="round" />
      <polyline :points="map.path" fill="none" stroke="#C8402B" stroke-width="3" stroke-linejoin="round" stroke-linecap="round" />
      <circle :cx="map.b[0]" :cy="map.b[1]" r="6" fill="#fff" stroke="#0B2149" stroke-width="3" />
      <circle :cx="map.a[0]" :cy="map.a[1]" r="6" fill="#0B2149" stroke="#fff" stroke-width="2" />
    </svg>
    <figcaption class="small mute"><span>{{ L('Plný bod je štart, prázdny cieľ.', 'Solid dot is the start, hollow the finish.') }}</span> <span>{{ L('© prispievatelia OpenStreetMap', '© OpenStreetMap contributors') }}</span></figcaption>
  </figure>
</template>
