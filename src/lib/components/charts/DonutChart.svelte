<!-- DonutChart menampilkan hingga enam porsi; bagian berlebih digabung sebagai Lainnya. -->
<script module lang="ts">
  export interface DonutChartRow { label: string; value: number }
  export interface DonutChartProps { rows: DonutChartRow[]; formatValue?: (value: number) => string; label?: string }
</script>
<script lang="ts">
  import { formatQty } from "$lib/utils/format";
  let { rows, formatValue = formatQty, label = "Komposisi" }: DonutChartProps = $props();
  let data = $derived.by(() => { const valid = rows.filter(r => Number.isFinite(r.value) && r.value > 0); return valid.length > 6 ? [...valid.slice(0,5),{label:"Lainnya",value:valid.slice(5).reduce((s,r)=>s+r.value,0)}] : valid; });
  let total = $derived(data.reduce((s,r)=>s+r.value,0));
  let segments = $derived.by(() => { let offset = 0; return data.map((r,i)=>{ const share = r.value/total*100; const result = {...r, share, offset, color:`var(--chart-${i+1})`}; offset += share; return result; }); });
</script>
{#if total > 0}
<div class="layout"><svg viewBox="0 0 120 120" role="img" aria-label={label}><circle cx="60" cy="60" r="42" class="track"/>{#each segments as s}<circle cx="60" cy="60" r="42" pathLength="100" fill="none" stroke={s.color} stroke-width="16" stroke-dasharray={`${s.share} ${100-s.share}`} stroke-dashoffset={-s.offset} transform="rotate(-90 60 60)"><title>{s.label}: {formatValue(s.value)} ({formatQty(s.share,1)}%)</title></circle>{/each}</svg><ul>{#each segments as s}<li aria-label={`${s.label}: ${formatValue(s.value)}, ${formatQty(s.share,1)} persen`}><span class="swatch" style:background={s.color}></span><span class="name">{s.label}</span><strong>{formatValue(s.value)}</strong><span class="pct">{formatQty(s.share,1)}%</span></li>{/each}</ul></div>
<details><summary>Lihat tabel data</summary><div class="scroll"><table><thead><tr><th>Label</th><th>Nilai</th><th>Porsi</th></tr></thead><tbody>{#each segments as s}<tr><td>{s.label}</td><td>{formatValue(s.value)}</td><td>{formatQty(s.share,1)}%</td></tr>{/each}</tbody></table></div></details>
{:else}<p class="empty">Belum ada data.</p>{/if}
<style>
.layout{display:flex;align-items:center;gap:20px;flex-wrap:wrap}svg{width:150px;max-width:100%;flex:none}.track{fill:none;stroke:var(--bg-hover);stroke-width:16}ul{list-style:none;padding:0;margin:0;flex:1;min-width:min(220px,100%);display:grid;gap:10px}li{display:grid;grid-template-columns:10px minmax(0,1fr) auto auto;gap:8px;align-items:center;font-size:var(--text-sm)}li:focus-visible{outline:2px solid var(--focus-ring);outline-offset:3px}.name{overflow-wrap:anywhere}.swatch{width:10px;height:10px;border-radius:2px}.pct{color:var(--text-secondary);font-size:var(--text-xs)}details{margin-top:16px;font-size:var(--text-sm);color:var(--text-secondary)}summary{cursor:pointer}summary:focus-visible{outline:2px solid var(--focus-ring)}.scroll{overflow:auto}table{width:100%;border-collapse:collapse;margin-top:8px;text-align:left}th,td{padding:6px;border-bottom:1px solid var(--border)}td:not(:first-child),th:not(:first-child){text-align:right}.empty{color:var(--text-muted);font-size:var(--text-sm)}
</style>
