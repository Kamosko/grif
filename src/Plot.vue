<script setup>
import { computed } from 'vue'
const p = defineProps({ v: Array, on: Number, band: Array, bars: Boolean, tall: Boolean, color: String, label: String })
defineEmits(['hover'])
const ok = computed(() => p.v.filter((x) => x != null))
const lo = computed(() => (p.bars ? 0 : Math.min(...ok.value, ...(p.band ?? [])) - 4))
const hi = computed(() => Math.max(...ok.value, ...(p.band ?? []), 1) + (p.bars ? 0 : 4))
const y = (x) => 100 - (x - lo.value) / (hi.value - lo.value) * 100
// chýbajúci deň čiaru preruší
const path = computed(() => p.v.map((x, i) => (x == null ? '' : (p.v[i - 1] == null ? 'M' : 'L') + (i + 0.5) / p.v.length * 100 + ' ' + y(x))).join(''))
</script>
<template>
  <div class="plot" :class="{ tall }" role="img" :aria-label="label" @mouseleave="$emit('hover', null)">
    <span v-if="band" class="band" :style="{ top: y(band[1]) + '%', height: y(band[0]) - y(band[1]) + '%' }"></span>
    <div class="hit"><div v-for="(x, i) in v" :key="i" :class="{ on: i === on }" @mouseenter="$emit('hover', i)"><i v-if="bars && x" :style="{ height: 100 - y(x) + '%', background: color }"></i></div></div>
    <svg v-if="!bars && ok.length" viewBox="0 0 100 100" preserveAspectRatio="none" style="pointer-events: none"><path :d="path" fill="none" :stroke="color" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" vector-effect="non-scaling-stroke" /></svg>
  </div>
</template>
