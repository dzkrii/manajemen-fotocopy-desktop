<!-- BarList menerima rows berisi label dan value; maxItems membatasi daftar, sisanya digabung. -->
<script module lang="ts">
  export interface BarListRow { label: string; value: number }
  export interface BarListProps { rows: BarListRow[]; maxItems?: number; formatValue?: (value: number) => string; label?: string }
</script>
<script lang="ts">
  import { formatQty } from "$lib/utils/format";
  let { rows, maxItems = 6, formatValue = formatQty, label = "Grafik batang" }: BarListProps = $props();
  let data = $derived.by(() => { const sorted = rows.filter(r => Number.isFinite(r.value)).toSorted((a,b) => Number(a.label==="Lainnya")-Number(b.label==="Lainnya") || b.value-a.value); const n = Math.max(1, Math.floor(maxItems)); return sorted.length > n ? [...sorted.slice(0,n-1), {label:"Lainnya",value:sorted.slice(n-1).reduce((sum,r)=>sum+r.value,0)}] : sorted; });
  let max = $derived(Math.max(0,...data.map(r=>r.value)));
</script>
{#if data.length}
  <div class="bars" aria-label={label}>
    {#each data as row, i (i)}
      <div class="row" aria-label={`${row.label}: ${formatValue(row.value)}`}><div class="labels"><span>{row.label}</span><strong>{formatValue(row.value)}</strong></div><svg viewBox="0 0 100 8" preserveAspectRatio="none" aria-hidden="true"><rect width="100" height="8" rx="4" class="track"/><rect width={max ? Math.max(0,row.value)/max*100 : 0} height="8" rx="4" class="bar"/></svg></div>
    {/each}
  </div>
  <details><summary>Lihat tabel data</summary><div class="table-scroll"><table><thead><tr><th>Label</th><th>Nilai</th></tr></thead><tbody>{#each data as row}<tr><td>{row.label}</td><td>{formatValue(row.value)}</td></tr>{/each}</tbody></table></div></details>
{:else}<p class="empty">Belum ada data.</p>{/if}
<style>
 .bars{display:grid;gap:14px}.row{min-width:0;border-radius:var(--radius-sm)}.row:focus-visible{outline:2px solid var(--focus-ring);outline-offset:4px}.labels{display:flex;justify-content:space-between;gap:12px;font-size:var(--text-sm);margin-bottom:6px}.labels span{overflow-wrap:anywhere}.labels strong{font-variant-numeric:tabular-nums;white-space:nowrap}svg{display:block;width:100%;height:8px}.track{fill:var(--bg-hover)}.bar{fill:var(--chart-1)}details{margin-top:16px;font-size:var(--text-sm);color:var(--text-secondary)}summary{cursor:pointer}summary:focus-visible{outline:2px solid var(--focus-ring)}.table-scroll{overflow:auto}table{width:100%;border-collapse:collapse;margin-top:8px;text-align:left}th,td{padding:6px;border-bottom:1px solid var(--border)}td:last-child,th:last-child{text-align:right}.empty{color:var(--text-muted);font-size:var(--text-sm)}
</style>
