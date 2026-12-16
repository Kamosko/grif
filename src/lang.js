import { ref, watchEffect } from 'vue'

export const lang = ref('sk')
/** Text v zvolenom jazyku; obe verzie stoja pri sebe na mieste použitia. */
export const L = (sk, en) => (lang.value === 'en' ? en : sk)
export const locale = () => L('sk', 'en-GB')
watchEffect(() => { document.documentElement.lang = lang.value })
