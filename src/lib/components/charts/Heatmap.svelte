<!-- Heatmap menerima matriks tujuh hari × 24 jam, dimulai Senin; nilai kosong dianggap nol. -->
<script module lang="ts">
  export interface HeatmapProps { matrix: number[][]; formatValue?: (value: number) => string; label?: string }
</script>
<script lang="ts">
  import { formatQty } from "$lib/utils/format";
  let { matrix, formatValue = formatQty, label = "Transaksi menurut hari dan jam" }: HeatmapProps = $props();
  const days = ["Senin","Selasa","Rabu","Kamis","Jumat","Sabtu","Minggu"];
  let values = $derived(days.map((_,d)=>Array.from({length:24},(_,h)=>Number.isFinite(matrix[d]?.[h]) ? Math.max(0,matrix[d][h]) : 0)));
  let max = $derived(Math.max(0,...values.flat()));
  let active = $state<{day:number;hour:number} | null>(null);
  function level(v:number) { return v <= 0 || max <= 0 ? 0 : Math.min(4,Math.ceil(v/max*4)); }
</script>
<div class="scroll" role="region" aria-label={label}><div class="grid" style="--cols: 24"><span></span>{#each Array.from({length:24},(_,i)=>i) as hour}<span class="hour">{hour % 3 === 0 ? String(hour).padStart(2,"0") : ""}</span>{/each}{#each values as row, day}<span class="day">{days[day].slice(0,3)}</span>{#each row as value, hour}<button type="button" class="cell" style:background={`var(--chart-heat-${level(value)})`} aria-label={`${days[day]}, ${String(hour).padStart(2,"0")}.00: ${formatValue(value)}`} onfocus={() => active={day,hour}} onblur={() => active=null} onpointerenter={() => active={day,hour}} onpointerleave={() => active=null}></button>{/each}{/each}</div></div>
<p class="readout" aria-live="polite">{#if active}{days[active.day]}, {String(active.hour).padStart(2,"0")}.00: <strong>{formatValue(values[active.day][active.hour])}</strong>{:else}Arahkan penunjuk atau fokus ke kotak untuk melihat nilai.{/if}</p>
<div class="scale" aria-label="Skala intensitas"><span>Lebih sedikit</span>{#each [0,1,2,3,4] as level}<span class="swatch" style:background={`var(--chart-heat-${level})`}></span>{/each}<span>Lebih banyak</span></div>
<details><summary>Lihat tabel data</summary><div class="scroll"><table><thead><tr><th>Hari</th>{#each Array.from({length:24},(_,i)=>i) as hour}<th>{String(hour).padStart(2,"0")}.00</th>{/each}</tr></thead><tbody>{#each values as row, day}<tr><th>{days[day]}</th>{#each row as value}<td>{formatValue(value)}</td>{/each}</tr>{/each}</tbody></table></div></details>
<style>
.scroll{overflow-x:auto}.scroll:focus-visible,.cell:focus-visible,summary:focus-visible{outline:2px solid var(--focus-ring);outline-offset:2px}.grid{min-width:600px;display:grid;grid-template-columns:38px repeat(24,minmax(18px,1fr));gap:3px;align-items:center}.hour,.day{font-size:var(--text-xs);color:var(--text-muted)}.hour{text-align:center}.cell{aspect-ratio:1;border:0;border-radius:2px;cursor:pointer;padding:0}.cell:hover{box-shadow:0 0 0 2px var(--focus-ring)}.readout{min-height:1.5em;font-size:var(--text-sm);color:var(--text-secondary);margin:10px 0}.scale{display:flex;align-items:center;gap:4px;font-size:var(--text-xs);color:var(--text-secondary)}.swatch{width:12px;height:12px;border-radius:2px}details{margin-top:12px;font-size:var(--text-sm);color:var(--text-secondary)}summary{cursor:pointer}table{border-collapse:collapse;margin-top:8px;text-align:right}th,td{padding:6px;border-bottom:1px solid var(--border);white-space:nowrap}th:first-child{text-align:left}
</style>
