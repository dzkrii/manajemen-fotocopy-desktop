<script lang="ts">
  import { onMount } from "svelte";
  import { KasirController, parseQuickEntry } from "../controller.svelte";
  import type { PaymentMethod } from "$lib/types";
  import { formatRupiah, resolveEffectiveUnitPrice } from "$lib/utils/format";

  let { ctl }: { ctl: KasirController } = $props();
  let commandEl = $state<HTMLInputElement>();
  let paidEl = $state<HTMLInputElement>();
  let ticketEl = $state<HTMLElement>();
  let command = $state("");
  let candidateIndex = $state(0);
  let selectedRow = $state(0);
  let ticketMode = $state(false);
  let showHelp = $state(false);
  let qtyDigits = "";
  let qtyRow = -1;
  let qtyTimer: ReturnType<typeof setTimeout>;

  const match = $derived(parseQuickEntry(command, ctl.services));
  const candidates = $derived.by(() => {
    const words = command.toLowerCase().split(/[\s/,+&()\-]+/).filter((w) => w && !/^\d+$/.test(w));
    const found = ctl.services.filter((service) => service.active && (!words.length || words.some((word) => service.name.toLowerCase().includes(word) || (word === "fc" && service.category === "fotocopy"))));
    if (match) found.sort((a, b) => Number(b.id === match.service.id) - Number(a.id === match.service.id));
    return found.slice(0, 6);
  });
  const line = $derived(ctl.cartLines[Math.min(selectedRow, Math.max(0, ctl.cartLines.length - 1))]);
  const money = (n: number) => formatRupiah(n);

  onMount(() => commandEl?.focus());

  function focusCommand(clear = false) {
    ticketMode = false;
    if (clear) command = "";
    requestAnimationFrame(() => commandEl?.focus());
  }
  function addMatch(service = match?.service, qty = match?.qty) {
    if (!service || !qty) return;
    ctl.addToCart(service, qty);
    candidateIndex = 0;
    focusCommand(true);
  }
  function setMethod(method: PaymentMethod) { ctl.paymentMethod = method; }
  function quickExact() { ctl.setQuickCash(ctl.totalAmount); }
  function submit() { if (ctl.cartLines.length && !ctl.submitting) void ctl.checkout(); }
  function handleCommandKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown" && candidates.length) { e.preventDefault(); candidateIndex = (candidateIndex + 1) % candidates.length; }
    else if (e.key === "ArrowUp" && candidates.length) { e.preventDefault(); candidateIndex = (candidateIndex - 1 + candidates.length) % candidates.length; }
    else if (e.key === "Tab" && candidates[candidateIndex]) { e.preventDefault(); command = `${candidates[candidateIndex].name} ${match?.qty ?? ""}`.trim(); }
    else if (e.key === "Enter") { e.preventDefault(); addMatch(candidates[candidateIndex] ?? undefined); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); ticketMode = true; ticketEl?.focus(); }
  }
  function globalKeys(e: KeyboardEvent) {
    const target = e.target as HTMLElement;
    const editing = /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) || target.isContentEditable;
    if (e.key === "?" && !editing) { e.preventDefault(); showHelp = !showHelp; return; }
    if (e.key === "Escape") { e.preventDefault(); showHelp = false; focusCommand(); return; }
    if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); submit(); return; }
    if (e.key === "F1") { e.preventDefault(); setMethod("tunai"); }
    if (e.key === "F2") { e.preventDefault(); setMethod("transfer"); }
    if (e.key === "F3") { e.preventDefault(); setMethod("qris"); }
    if (e.key === "F4") { e.preventDefault(); paidEl?.focus(); }
    if (e.key === "=" ) { e.preventDefault(); quickExact(); }
    if (editing) return;
    if (ticketMode && ctl.cartLines.length) {
      if (e.key === "ArrowDown") { e.preventDefault(); selectedRow = Math.min(selectedRow + 1, ctl.cartLines.length - 1); }
      if (e.key === "ArrowUp") { e.preventDefault(); selectedRow = Math.max(0, selectedRow - 1); }
      if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); if (line) ctl.removeFromCart(line.service.id); selectedRow = Math.max(0, selectedRow - 1); }
      if (e.key === "+" || e.key === "=") { e.preventDefault(); if (line) ctl.updateQty(line.service.id, line.qty + 1); }
      if (e.key === "-") { e.preventDefault(); if (line) ctl.updateQty(line.service.id, line.qty - 1); }
      if (/^\d$/.test(e.key) && line) {
        qtyDigits = qtyRow === selectedRow ? `${qtyDigits}${e.key}` : e.key;
        qtyRow = selectedRow;
        ctl.updateQty(line.service.id, Number(qtyDigits));
        clearTimeout(qtyTimer);
        qtyTimer = setTimeout(() => { qtyDigits = ""; qtyRow = -1; }, 900);
      }
    }
  }
</script>

<svelte:window onkeydown={globalKeys} />

<main class="terminal">
  {#if ctl.lastSuccess}
    <section class="success" aria-live="polite">
      <div class="success-mark">✓</div><p class="eyebrow">TRANSAKSI TERSIMPAN</p>
      <h1>{ctl.lastSuccess.number}</h1><p>Total <strong>{money(ctl.lastSuccess.total)}</strong></p>
      <p>Kembalian <strong>{money(ctl.lastSuccess.change)}</strong></p>
      <button class="primary new" onclick={() => { ctl.dismissSuccess(); focusCommand(true); }}>Transaksi baru <kbd>Esc</kbd></button>
    </section>
  {:else}
    <header class="topline"><div><span class="lamp"></span><strong>KASIR / PERINTAH</strong><span class="muted"> · mode cepat</span></div><button class="help-trigger" onclick={() => showHelp = !showHelp} aria-label="Buka pintasan">?</button></header>
    {#if ctl.loading}<div class="status">Memuat layanan…</div>
    {:else if ctl.loadError}<div class="status error"><strong>Katalog gagal dimuat</strong><span>{ctl.loadError}</span><button class="secondary" onclick={() => void ctl.load()}>Muat ulang</button></div>
    {:else if ctl.services.length === 0}<div class="status">Belum ada layanan aktif di katalog.</div>
    {:else}
      <section class="command-zone" aria-label="Perintah layanan">
        <div class="prompt"><span aria-hidden="true">›</span><input bind:this={commandEl} bind:value={command} onkeydown={handleCommandKey} placeholder="Ketik layanan, contoh: fc a4 60" aria-label="Perintah layanan" autocomplete="off" /><kbd>ENTER</kbd></div>
        {#if command}
          {#if match}
            {@const previewPrice = resolveEffectiveUnitPrice(match.service, match.qty)}
            <div class="preview"><span>{match.service.name} <b>× {match.qty.toLocaleString("id-ID")}</b></span><span>{money(previewPrice.unitPrice)} / {match.service.unit}{#if previewPrice.appliedTier} <b>(tier)</b>{/if} → <strong>{money(previewPrice.unitPrice * match.qty)}</strong></span></div>
          {:else}<div class="no-match">Tidak cocok. Coba nama layanan + jumlah, misalnya <button onclick={() => command = "fc a4 60"}>fc a4 60</button>.</div>{/if}
          {#if candidates.length}<div class="candidates" aria-label="Kandidat layanan">{#each candidates as service, i (service.id)}<button class:chosen={i === candidateIndex} onclick={() => addMatch(service, match?.qty ?? 1)}><span>{service.name}</span><span>{money(service.price)} / {service.unit}</span></button>{/each}</div>{/if}
        {:else}<p class="hint">Contoh: <code>fc a4 60</code> · <code>60 print warna</code> · <code>jilid 2</code></p>{/if}
      </section>

      <section class="ticket" aria-label="Tiket transaksi" bind:this={ticketEl} tabindex="-1">
        <div class="ticket-head"><div><span class="eyebrow">TIKET</span><span class="muted">{ctl.cartLines.length} baris · {ctl.totalItemsCount.toLocaleString("id-ID")} unit</span></div>{#if ctl.cartLines.length}<button class="clear" onclick={() => { ctl.clearCart(); focusCommand(); }}>Kosongkan tiket</button>{/if}</div>
        <div class="table-wrap"><table><thead><tr><th>Layanan</th><th>Jumlah</th><th>Harga / unit</th><th class="right">Subtotal</th></tr></thead><tbody>
          {#each ctl.cartLines as item, i (item.service.id)}<tr class:active={ticketMode && i === selectedRow} onclick={() => { selectedRow = i; ticketMode = true; }}><td class="service-name" title={item.service.name}>{item.service.name}{#if item.appliedTier}<small>Tier {item.appliedTier.minQty.toLocaleString("id-ID")}: {money(item.unitPrice)}/{item.service.unit}</small>{/if}</td><td class="num">{item.qty.toLocaleString("id-ID")}</td><td class="num">{money(item.unitPrice)}</td><td class="num right">{money(item.subtotal)}</td></tr>{/each}
          {#if ctl.cartLines.length === 0}<tr><td colspan="4" class="empty">Tiket kosong <span>· mulai ketik di bilah perintah</span></td></tr>{/if}
        </tbody></table></div>
      </section>
      <section class="checkout">
        <div class="identity"><label>Pelanggan <input class="field-input" bind:value={ctl.customerName} placeholder="Opsional" /></label><label>Catatan <input class="field-input" bind:value={ctl.note} placeholder="Opsional" /></label></div>
        <div class="pay-row"><div class="methods" aria-label="Metode pembayaran"><button class:selected={ctl.paymentMethod === "tunai"} onclick={() => setMethod("tunai")}>Tunai <kbd>F1</kbd></button><button class:selected={ctl.paymentMethod === "transfer"} onclick={() => setMethod("transfer")}>Transfer <kbd>F2</kbd></button><button class:selected={ctl.paymentMethod === "qris"} onclick={() => setMethod("qris")}>QRIS <kbd>F3</kbd></button></div>
          <label class="paid-label">Dibayar <input bind:this={paidEl} class="paid-input" value={ctl.paidInput} oninput={(e) => ctl.paidInput = e.currentTarget.value.replace(/[^\d]/g, "")} inputmode="numeric" aria-label="Nominal dibayar" /></label><button class="exact" onclick={quickExact}>Uang pas <kbd>=</kbd></button>
          <div class="change"><small>KEMBALIAN</small><strong class:negative={ctl.changeAmount < 0}>{money(ctl.changeAmount)}</strong></div><div class="grand"><small>TOTAL TAGIHAN</small><strong>{money(ctl.totalAmount)}</strong></div><button class="primary" disabled={ctl.cartLines.length === 0 || ctl.submitting} onclick={submit}>{ctl.submitting ? "Menyimpan…" : "Bayar"}<kbd>⌃↵</kbd></button>
        </div>{#if ctl.submitError}<p class="submit-error" role="alert">{ctl.submitError}</p>{/if}
        <p class="shortcuts">↑↓ baris tiket · Esc perintah · +/− jumlah · Del hapus · F1–F3 metode · F4 nominal · Ctrl+Enter bayar · ? pintasan</p>
      </section>
    {/if}
    {#if showHelp}<div class="scrim" role="presentation" onclick={() => showHelp = false}><div class="help" role="dialog" aria-modal="true" aria-labelledby="help-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()}><div class="help-head"><h2 id="help-title">Pintasan kasir</h2><button onclick={() => showHelp = false} aria-label="Tutup">×</button></div><dl><dt>Enter</dt><dd>Tambahkan layanan dari perintah</dd><dt>↑ / ↓</dt><dd>Pilih kandidat · di tiket pindah baris</dd><dt>Tab</dt><dd>Terima nama kandidat</dd><dt>Esc</dt><dd>Fokuskan bilah perintah / tutup dialog</dd><dt>Angka</dt><dd>Ganti jumlah baris tiket terpilih</dd><dt>+ / −</dt><dd>Tambah atau kurangi satu</dd><dt>Delete</dt><dd>Hapus baris terpilih</dd><dt>F1 / F2 / F3</dt><dd>Tunai / transfer / QRIS</dd><dt>F4</dt><dd>Fokus nominal dibayar</dd><dt>=</dt><dd>Isi uang pas</dd><dt>Ctrl + Enter</dt><dd>Selesaikan pembayaran</dd><dt>?</dt><dd>Tutup daftar pintasan</dd></dl></div></div>{/if}
  {/if}
</main>

<style>
  .terminal{height:100%;min-height:0;display:flex;flex-direction:column;gap:14px;padding:22px clamp(18px,3vw,40px) 16px;background:var(--bg-app);color:var(--text-primary);font-size:var(--text-sm)}
  .topline,.ticket-head,.help-head{display:flex;align-items:center;justify-content:space-between}.topline{height:28px;flex:none;font-family:var(--font-mono);font-size:var(--text-xs);letter-spacing:.04em}.lamp{display:inline-block;width:8px;height:8px;border-radius:50%;background:var(--success);margin-right:9px}.muted{color:var(--text-muted);font-weight:400}.help-trigger{border:1px solid var(--border-strong);background:var(--bg-surface);border-radius:var(--radius-sm);width:30px;height:30px;font-weight:700}
  .command-zone{flex:none;border:1px solid var(--border-strong);border-radius:var(--radius-lg);background:var(--bg-surface);overflow:hidden;box-shadow:var(--shadow-sm)}.prompt{display:flex;align-items:center;gap:12px;padding:10px 15px;min-height:60px;font-family:var(--font-mono)}.prompt>span{font-size:26px;color:var(--accent);line-height:1}.prompt input{flex:1;min-width:0;border:0;outline:0;background:transparent;font:500 17px var(--font-mono);color:var(--text-primary)}kbd{font:600 10px var(--font-mono);color:var(--text-muted);background:var(--bg-subtle);border:1px solid var(--border);border-radius:4px;padding:3px 6px;white-space:nowrap}.preview{display:flex;justify-content:space-between;gap:12px;padding:9px 16px;background:var(--accent-soft);border-top:1px solid var(--accent-border);font-family:var(--font-mono);font-size:var(--text-xs)}.preview strong{color:var(--accent)}.hint,.no-match{padding:0 16px 11px;color:var(--text-muted);font-size:var(--text-xs)}.hint code{font-family:var(--font-mono);color:var(--text-secondary);background:var(--bg-subtle);padding:2px 4px;border-radius:3px}.no-match{padding-top:10px;color:var(--danger)}.no-match button{border:0;background:none;color:var(--accent);text-decoration:underline;cursor:pointer}.candidates{border-top:1px solid var(--border);display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:1px;background:var(--border)}.candidates button{display:flex;justify-content:space-between;gap:8px;min-width:0;padding:7px 12px;border:0;background:var(--bg-surface);text-align:left;color:var(--text-secondary);font-size:var(--text-xs)}.candidates button span:first-child{overflow-wrap:anywhere}.candidates button span+span{flex:none;color:var(--text-muted);font-family:var(--font-mono);font-size:10px}.candidates button.chosen{background:var(--bg-active);color:var(--text-primary)}
  .ticket{flex:1;min-height:90px;display:flex;flex-direction:column;border:1px solid var(--border);border-radius:var(--radius-lg);background:var(--bg-surface);overflow:hidden}.ticket-head{padding:9px 14px;border-bottom:1px solid var(--border);flex:none}.ticket-head>div{display:flex;align-items:center;gap:12px}.eyebrow{font:700 10px var(--font-mono);letter-spacing:.12em;color:var(--text-muted)}.clear{border:0;background:transparent;color:var(--danger);font-size:var(--text-xs)}.table-wrap{overflow:auto;min-height:0;flex:1}table{width:100%;border-collapse:collapse;table-layout:fixed}th{text-align:left;padding:7px 12px;color:var(--text-muted);font-size:10px;text-transform:uppercase;letter-spacing:.07em;font-weight:600;background:var(--bg-subtle);position:sticky;top:0}th:first-child{width:45%}th:nth-child(2){width:14%}th:nth-child(3){width:19%}td{padding:6px 12px;border-top:1px solid var(--border);font-variant-numeric:tabular-nums}tr.active td{background:var(--accent-soft)}td.service-name{font-weight:600;overflow-wrap:anywhere;line-height:1.25}td small{display:block;color:var(--success);font-size:10px;font-weight:500}.num{font-family:var(--font-mono);font-size:var(--text-xs)}.right{text-align:right}.empty{text-align:center;color:var(--text-muted);padding:24px}.empty span{color:var(--text-secondary)}
  .checkout{flex:none;border:1px solid var(--border);border-radius:var(--radius-lg);background:var(--bg-surface);padding:11px 14px 9px;box-shadow:var(--shadow-sm)}.identity{display:flex;gap:12px;margin-bottom:10px}.identity label,.paid-label{display:flex;align-items:center;gap:8px;color:var(--text-muted);font-size:var(--text-xs)}.identity label{flex:1;min-width:0}.field-input{min-width:0;flex:1;padding:6px 8px;border:1px solid var(--border);border-radius:var(--radius-sm);background:var(--bg-subtle);font-size:var(--text-xs)}.pay-row{display:flex;align-items:center;gap:10px;flex-wrap:wrap}.methods{display:flex;gap:3px;padding:3px;border:1px solid var(--border);border-radius:var(--radius-md)}.methods button{display:flex;align-items:center;gap:6px;border:0;border-radius:5px;background:transparent;padding:5px 7px;font-size:11px;color:var(--text-secondary)}.methods button.selected{background:var(--accent-soft);color:var(--accent);font-weight:700}.paid-label{margin-left:auto}.paid-input{width:120px;min-height:34px;padding:6px 9px;text-align:right;font:600 var(--text-sm) var(--font-mono);border:1px solid var(--border-strong);border-radius:var(--radius-sm);background:var(--bg-surface)}.exact{min-height:34px;border:1px solid var(--border-strong);border-radius:var(--radius-sm);background:var(--bg-surface);font-size:11px;padding:4px 8px}.change,.grand{display:flex;flex-direction:column;min-width:98px}.change small,.grand small{font-size:9px;letter-spacing:.08em;color:var(--text-muted)}.change strong,.grand strong{font:600 13px var(--font-mono);font-variant-numeric:tabular-nums}.change .negative{color:var(--danger)}.grand strong{font-size:17px}.primary{display:inline-flex;justify-content:center;align-items:center;gap:9px;min-height:40px;padding:7px 14px;border:0;border-radius:var(--radius-md);background:var(--accent);color:white;font-weight:700}.primary:disabled{opacity:.45;cursor:not-allowed}.primary kbd{color:white;background:rgba(255,255,255,.15);border-color:rgba(255,255,255,.3)}.shortcuts{margin-top:9px;padding-top:8px;border-top:1px solid var(--border);color:var(--text-muted);font:10px var(--font-mono);white-space:normal}.submit-error{color:var(--danger);font-size:var(--text-xs);margin-top:7px}.status{margin:auto;text-align:center;color:var(--text-secondary);display:flex;flex-direction:column;align-items:center;gap:10px}.status.error{color:var(--danger)}.secondary{background:var(--bg-surface);border:1px solid var(--border-strong);border-radius:var(--radius-md);padding:7px 12px}
  .success{margin:auto;display:flex;flex-direction:column;align-items:center;gap:10px;text-align:center}.success-mark{display:grid;place-items:center;width:58px;height:58px;border:1px solid var(--success-border);border-radius:50%;background:var(--success-soft);color:var(--success);font-size:28px}.success h1{font:700 26px var(--font-mono);letter-spacing:.02em}.success p{color:var(--text-secondary)}.success strong{font-family:var(--font-mono);color:var(--text-primary)}.new{margin-top:14px}.new kbd{color:white}.scrim{position:fixed;inset:0;z-index:20;display:grid;place-items:center;padding:20px;background:rgba(0,0,0,.45)}.help{width:min(500px,100%);max-height:90vh;overflow:auto;padding:20px;border:1px solid var(--border);border-radius:var(--radius-lg);background:var(--bg-surface);box-shadow:var(--shadow-md)}.help h2{font-size:var(--text-lg)}.help-head button{border:0;background:transparent;font-size:24px}.help dl{display:grid;grid-template-columns:130px 1fr;gap:8px 14px;margin:18px 0 0}.help dt{font:600 var(--text-xs) var(--font-mono);color:var(--accent)}.help dd{margin:0;color:var(--text-secondary);font-size:var(--text-xs)}
  button,input{font-family:inherit}button:focus-visible,input:focus-visible{outline:2px solid var(--accent);outline-offset:2px}.primary,.help-trigger,.clear,.methods button,.exact,.candidates button{cursor:pointer}.primary,.help-trigger,.exact{transition:background-color 120ms ease-out}.primary:not(:disabled):active,.exact:active,.help-trigger:active{transform:scale(.98)}
  @media(max-height:720px){.terminal{gap:9px;padding-top:12px;padding-bottom:10px}.command-zone .prompt{min-height:50px}.checkout{padding:8px 12px 7px}.identity{margin-bottom:7px}.shortcuts{margin-top:6px;padding-top:6px}.ticket-head{padding:6px 12px}td{padding-top:4px;padding-bottom:4px}}
  @media(max-width:760px){.terminal{padding:14px;gap:10px}.pay-row{gap:7px}.paid-label{margin-left:0}.methods{order:0}.change,.grand{min-width:80px}.primary{flex:1}.candidates{grid-template-columns:1fr 1fr}.preview{flex-direction:column;gap:3px}.identity{flex-direction:column}.identity label{min-height:34px}.shortcuts{line-height:1.6}}
  @media(prefers-reduced-motion:reduce){*,*::before,*::after{scroll-behavior:auto!important;transition:none!important}}
</style>
