<!-- StatTile menerima nilai terformat, delta opsional, dan deret sparkline opsional. -->
<script module lang="ts">
  export interface StatTileProps { label: string; value: string; delta?: number | null; deltaLabel?: string; sparkline?: number[]; invert?: boolean }
</script>
<script lang="ts">
  import { formatQty } from "$lib/utils/format";
  let { label, value, delta = null, deltaLabel = "dibanding periode sebelumnya", sparkline = [], invert = false }: StatTileProps = $props();
  let valid = $derived(sparkline.filter(Number.isFinite));
  let path = $derived.by(()=>{const min=Math.min(0,...valid),max=Math.max(1,...valid), range=max-min;return valid.map((v,i)=>`${valid.length===1?50:i*100/(valid.length-1)},${28-(v-min)/range*24}`).join(" ");});
</script>
<section class="tile" aria-label={label}><div class="head"><span>{label}</span>{#if valid.length}<svg viewBox="0 0 100 32" role="img" aria-label={`Tren ${label}`}><polyline points={path}/></svg>{/if}</div><strong class="value">{value}</strong>{#if delta != null && Number.isFinite(delta)}<p class:up={invert ? delta < 0 : delta > 0} class:down={invert ? delta > 0 : delta < 0}><span aria-hidden="true">{delta > 0 ? "↑" : delta < 0 ? "↓" : "−"}</span> {delta > 0 ? "Naik" : delta < 0 ? "Turun" : "Tetap"} {formatQty(Math.abs(delta),1)}% <span class="context">{deltaLabel}</span></p>{:else}<p class="context">Tidak ada pembanding</p>{/if}{#if valid.length}<details><summary>Lihat data tren</summary><table><thead><tr><th>Urutan</th><th>Nilai</th></tr></thead><tbody>{#each valid as item, i}<tr><td>{i+1}</td><td>{formatQty(item)}</td></tr>{/each}</tbody></table></details>{/if}</section>
<style>
.tile{min-width:0;padding:var(--space-5);background:var(--tactile-card);box-shadow:var(--shadow-card);border-radius:var(--radius-md)}.head{display:flex;justify-content:space-between;gap:8px;align-items:start;color:var(--text-secondary);font-size:var(--text-sm)}svg{width:74px;height:26px;flex:none}polyline{fill:none;stroke:var(--chart-1);stroke-width:2;vector-effect:non-scaling-stroke}.value{display:block;font-size:var(--text-2xl);line-height:1.2;margin-top:10px;overflow-wrap:anywhere}p{font-size:var(--text-xs);margin:8px 0 0}.up{color:var(--success)}.down{color:var(--danger)}.context{color:var(--text-secondary)}details{margin-top:10px;font-size:var(--text-xs);color:var(--text-secondary)}summary{cursor:pointer}summary:focus-visible{outline:2px solid var(--focus-ring)}table{width:100%;border-collapse:collapse;margin-top:8px;text-align:left}th,td{padding:4px;border-bottom:1px solid var(--border)}td:last-child,th:last-child{text-align:right}
</style>
