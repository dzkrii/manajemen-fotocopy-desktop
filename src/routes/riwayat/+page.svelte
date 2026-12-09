<script lang="ts">
  import { segmentedIndicator } from "$lib/actions/segmentedIndicator";
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { Transaction, TransactionStatus } from "$lib/types";
  import {
    extractErrorMessage,
    formatDateTime,
    formatQty,
    formatRupiah,
    offsetLocalISO,
    paymentMethodLabel,
    statusLabel,
    todayLocalISO,
  } from "$lib/utils/format";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  const PAGE_SIZE = 20;

  let dateFrom = $state(todayLocalISO());
  let dateTo = $state(todayLocalISO());
  let statusFilter = $state<TransactionStatus | "">("");

  let transactions = $state<Transaction[]>([]);
  let currentPage = $state(1);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let rangeError = $state<string | null>(null);

  let selectedId = $state<string | null>(null);
  let selectedDetail = $state<Transaction | null>(null);
  let detailLoading = $state(false);
  let detailError = $state<string | null>(null);

  let voidTarget = $state<Transaction | null>(null);
  let voidBusy = $state(false);

  const totalPages = $derived(Math.max(1, Math.ceil(transactions.length / PAGE_SIZE)));
  const pagedTransactions = $derived.by(() => {
    const safePage = Math.min(currentPage, totalPages);
    const start = (safePage - 1) * PAGE_SIZE;
    return transactions.slice(start, start + PAGE_SIZE);
  });
  const pageStart = $derived(transactions.length === 0 ? 0 : (currentPage - 1) * PAGE_SIZE + 1);
  const pageEnd = $derived(Math.min(currentPage * PAGE_SIZE, transactions.length));

  const activeQuickRange = $derived.by<"today" | "7days" | "all" | "custom">(() => {
    if (!dateFrom && !dateTo) return "all";
    const today = todayLocalISO();
    if (dateFrom === today && dateTo === today) return "today";
    if (dateFrom === offsetLocalISO(-6) && dateTo === today) return "7days";
    return "custom";
  });

  async function loadTransactions() {
    if (dateFrom && dateTo && dateFrom > dateTo) {
      rangeError = "Tanggal mulai harus sebelum atau sama dengan tanggal akhir.";
      loading = false;
      return;
    }

    rangeError = null;
    loading = true;
    error = null;
    try {
      const list = await api.transactionsList({
        dateFrom: dateFrom || undefined,
        dateTo: dateTo || undefined,
        status: statusFilter || undefined,
      });
      transactions = list;
      currentPage = 1;

      if (list.length === 0) {
        selectedId = null;
        selectedDetail = null;
        detailError = null;
      } else {
        const stillExists = list.find((t) => t.id === selectedId);
        const targetId = stillExists ? stillExists.id : list[0].id;
        await selectTransaction(targetId);
      }
    } catch (err) {
      error = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  async function selectTransaction(id: string) {
    selectedId = id;
    detailLoading = true;
    detailError = null;
    try {
      selectedDetail = await api.transactionGet(id);
    } catch (err) {
      detailError = extractErrorMessage(err);
      selectedDetail = null;
    } finally {
      detailLoading = false;
    }
  }

  function applyQuickRange(daysBack: number | "all") {
    if (daysBack === "all") {
      dateFrom = "";
      dateTo = "";
    } else {
      dateFrom = offsetLocalISO(-daysBack);
      dateTo = todayLocalISO();
    }
    loadTransactions();
  }

  async function handleVoidConfirm(reason?: string) {
    if (!voidTarget) return;
    voidBusy = true;
    try {
      const updated = await api.transactionVoid(voidTarget.id, reason);
      toast.success(
        `Transaksi ${updated.number} dibatalkan`,
        "Stok bahan otomatis dikembalikan.",
      );
      voidTarget = null;
      await loadTransactions();
    } catch (err) {
      toast.error("Gagal membatalkan transaksi", extractErrorMessage(err));
    } finally {
      voidBusy = false;
    }
  }

  onMount(() => {
    loadTransactions();
  });
</script>

<svelte:head>
  <title>{storeDisplayName} — Riwayat transaksi</title>
</svelte:head>

<div class="page-shell riwayat-page">
  <header class="page-header">
    <div>
      <h1 class="page-title">Riwayat transaksi</h1>
      <p class="page-subtitle">Daftar transaksi kasir, rincian item, dan pembatalan transaksi.</p>
    </div>
    <button type="button" class="btn btn-secondary tactile-btn" onclick={loadTransactions} disabled={loading}>
      <Icon name="refresh" size={16} />
      Muat ulang
    </button>
  </header>

  <section class="card filter-card" aria-label="Filter riwayat transaksi">
    <div class="filter-grid">
      <label class="field">
        <span class="field-label">Dari tanggal</span>
        <input
          type="date"
          name="dateFrom"
          class="input well-input"
          bind:value={dateFrom}
          onchange={loadTransactions}
          aria-invalid={rangeError ? "true" : undefined}
          aria-describedby={rangeError ? "riwayat-range-error" : undefined}
        />
      </label>
      <label class="field">
        <span class="field-label">Sampai tanggal</span>
        <input
          type="date"
          name="dateTo"
          class="input well-input"
          bind:value={dateTo}
          onchange={loadTransactions}
          aria-invalid={rangeError ? "true" : undefined}
          aria-describedby={rangeError ? "riwayat-range-error" : undefined}
        />
      </label>
      <label class="field">
        <span class="field-label">Status</span>
        <select name="statusFilter" class="select well-input" bind:value={statusFilter} onchange={loadTransactions}>
          <option value="">Semua status</option>
          <option value="selesai">Selesai</option>
          <option value="batal">Batal</option>
        </select>
      </label>
      <div class="segmented-track" use:segmentedIndicator role="radiogroup" aria-label="Pilihan rentang cepat">
        <button
          type="button"
          role="radio"
          aria-checked={activeQuickRange === "today"}
          class={["segmented-option", activeQuickRange === "today" && "active"]}
          onclick={() => applyQuickRange(0)}
        >
          Hari ini
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={activeQuickRange === "7days"}
          class={["segmented-option", activeQuickRange === "7days" && "active"]}
          onclick={() => applyQuickRange(6)}
        >
          7 hari
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={activeQuickRange === "all"}
          class={["segmented-option", activeQuickRange === "all" && "active"]}
          onclick={() => applyQuickRange("all")}
        >
          Semua
        </button>
      </div>
    </div>

    {#if rangeError}
      <p id="riwayat-range-error" class="filter-error wrap-word" role="alert">
        <span>{rangeError}</span>
      </p>
    {/if}
  </section>

  {#if error}
    <ErrorBanner message={error} onretry={loadTransactions} />
  {:else if loading}
    <div class="split-view" aria-busy="true" aria-label="Memuat riwayat transaksi">
      <div class="table-wrap">
        <table class="table trx-table">
          <thead>
            <tr>
              <th>Nomor &amp; waktu</th>
              <th class="col-desktop">Pelanggan</th>
              <th class="col-desktop">Metode</th>
              <th class="col-desktop">Total</th>
              <th class="col-desktop">Status</th>
            </tr>
          </thead>
          <tbody>
            {#each [1, 2, 3, 4, 5] as row (row)}
              <tr class="skeleton-row">
                <td><span class="skeleton-bar w-code"></span></td>
                <td class="col-desktop"><span class="skeleton-bar w-name"></span></td>
                <td class="col-desktop"><span class="skeleton-bar w-sm"></span></td>
                <td class="col-desktop"><span class="skeleton-bar w-sm"></span></td>
                <td class="col-desktop"><span class="skeleton-bar w-sm"></span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <aside class="card detail-panel" aria-label="Memuat detail transaksi">
        <div class="state-box" role="status">Memuat riwayat transaksi…</div>
      </aside>
    </div>
  {:else if transactions.length === 0}
    <EmptyState
      title="Belum ada transaksi"
      description="Tidak ada transaksi yang sesuai dengan rentang tanggal atau filter status ini."
    >
      {#snippet action()}
        <button type="button" class="btn btn-secondary tactile-btn" onclick={() => applyQuickRange("all")}>
          Tampilkan semua transaksi
        </button>
      {/snippet}
    </EmptyState>
  {:else}
    <div class="split-view">
      <div class="table-column">
        <div class="table-wrap" role="region" aria-label="Daftar transaksi">
          <table class="table trx-table">
            <thead>
              <tr>
                <th>Nomor &amp; waktu</th>
                <th class="col-desktop">Pelanggan</th>
                <th class="col-desktop">Metode</th>
                <th class="col-desktop">Total</th>
                <th class="col-desktop">Status</th>
              </tr>
            </thead>
            <tbody>
              {#each pagedTransactions as trx (trx.id)}
                {@const customerLabel = trx.customerName || "Pelanggan umum"}
                <tr
                  class={[
                    "clickable",
                    selectedId === trx.id && "selected",
                    trx.status === "batal" && "row-inactive",
                  ]}
                  onclick={() => selectTransaction(trx.id)}
                >
                  <td class="trx-main-cell">
                    <div class="trx-row-head">
                      <button
                        type="button"
                        class="trx-select-btn tabular"
                        aria-pressed={selectedId === trx.id}
                        onclick={(e) => {
                          e.stopPropagation();
                          selectTransaction(trx.id);
                        }}
                      >
                        {trx.number}
                      </button>
                      <span
                        class={[
                          "status-dot-label",
                          "mobile-only-status",
                          trx.status === "selesai" ? "is-success" : "is-danger",
                        ]}
                      >
                        <span class="status-dot" aria-hidden="true"></span>
                        <span>{statusLabel(trx.status)}</span>
                      </span>
                    </div>
                    <div class="trx-time tabular">{formatDateTime(trx.createdAt)}</div>
                    <div class="trx-mobile-meta">
                      <span class="cell-truncate" title={customerLabel}>{customerLabel}</span>
                      <span aria-hidden="true">•</span>
                      <span>{paymentMethodLabel(trx.paymentMethod)}</span>
                      <span aria-hidden="true">•</span>
                      <span class="tabular mobile-total">{formatRupiah(trx.total)}</span>
                    </div>
                  </td>
                  <td class="col-desktop">
                    <span class="cell-truncate" title={customerLabel}>{customerLabel}</span>
                  </td>
                  <td class="col-desktop">{paymentMethodLabel(trx.paymentMethod)}</td>
                  <td class="col-desktop tabular">
                    {formatRupiah(trx.total)}
                  </td>
                  <td class="col-desktop">
                    <span
                      class={[
                        "status-dot-label",
                        trx.status === "selesai" ? "is-success" : "is-danger",
                      ]}
                    >
                      <span class="status-dot" aria-hidden="true"></span>
                      <span>{statusLabel(trx.status)}</span>
                    </span>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>

        {#if totalPages > 1}
          <nav class="table-pager" aria-label="Navigasi halaman transaksi">
            <span class="pager-count tabular">
              Menampilkan {pageStart}–{pageEnd} dari {transactions.length}
            </span>
            <div class="pager-actions">
              <button
                type="button"
                class="btn btn-secondary tactile-btn"
                disabled={currentPage <= 1}
                onclick={() => (currentPage = Math.max(1, currentPage - 1))}
              >
                Sebelumnya
              </button>
              <button
                type="button"
                class="btn btn-secondary tactile-btn"
                disabled={currentPage >= totalPages}
                onclick={() => (currentPage = Math.min(totalPages, currentPage + 1))}
              >
                Berikutnya
              </button>
            </div>
          </nav>
        {/if}
      </div>

      <aside class="card detail-panel" aria-label="Detail transaksi" aria-busy={detailLoading}>
        {#if detailLoading}
          <div class="state-box" role="status">Memuat rincian transaksi…</div>
        {:else if detailError}
          <ErrorBanner
            message={detailError}
            onretry={selectedId ? () => selectedId && selectTransaction(selectedId) : undefined}
          />
        {:else if selectedDetail}
          <div class="detail-head">
            <div class="detail-head-info">
              <h2 class="mono detail-number">{selectedDetail.number}</h2>
              <div class="detail-date tabular">{formatDateTime(selectedDetail.createdAt)}</div>
            </div>
            <span
              class={[
                "badge",
                "tactile-badge",
                selectedDetail.status === "selesai" ? "badge-success" : "badge-danger",
              ]}
            >
              {statusLabel(selectedDetail.status)}
            </span>
          </div>

          <div class="detail-meta">
            <div class="meta-row">
              <span class="meta-label">Pelanggan</span>
              <span class="meta-value wrap-word">{selectedDetail.customerName || "Pelanggan umum"}</span>
            </div>
            <div class="meta-row">
              <span class="meta-label">Metode bayar</span>
              <span class="meta-value">{paymentMethodLabel(selectedDetail.paymentMethod)}</span>
            </div>
            {#if selectedDetail.note}
              <div class="meta-row">
                <span class="meta-label">Catatan</span>
                <span class="meta-value wrap-word">{selectedDetail.note}</span>
              </div>
            {/if}
          </div>

          <div class="detail-items">
            <h3 class="section-label">Daftar layanan</h3>
            {#if selectedDetail.items && selectedDetail.items.length > 0}
              <ul class="item-list">
                {#each selectedDetail.items as item (item.id)}
                  <li class="item-row">
                    <div class="item-info">
                      <div class="item-name wrap-word">{item.nameSnapshot}</div>
                      <div class="item-sub tabular">
                        {formatQty(item.qty)} {item.unitSnapshot} × {formatRupiah(item.unitPrice)}
                      </div>
                    </div>
                    <div class="item-total tabular">{formatRupiah(item.subtotal)}</div>
                  </li>
                {/each}
              </ul>
            {:else}
              <p class="empty-items">Rincian item tidak tersedia.</p>
            {/if}
          </div>

          <div class="detail-totals tabular">
            <div class="tot-row tot-emphasis">
              <span>Total</span>
              <span>{formatRupiah(selectedDetail.total)}</span>
            </div>
            <div class="tot-row">
              <span>Dibayar</span>
              <span>{formatRupiah(selectedDetail.paid)}</span>
            </div>
            <div class="tot-row">
              <span>Kembalian</span>
              <span>{formatRupiah(selectedDetail.change)}</span>
            </div>
          </div>

          {#if selectedDetail.status === "selesai"}
            <div class="detail-actions">
              <button
                type="button"
                class="btn btn-danger-outline tactile-btn-card"
                onclick={() => (voidTarget = selectedDetail)}
              >
                Batalkan transaksi
              </button>
            </div>
          {/if}
        {:else}
          <div class="state-box">Pilih transaksi di tabel untuk melihat rincian.</div>
        {/if}
      </aside>
    </div>
  {/if}
</div>

<ConfirmDialog
  open={Boolean(voidTarget)}
  title={voidTarget ? `Batalkan ${voidTarget.number}?` : "Batalkan transaksi?"}
  message={voidTarget
    ? `Transaksi ${voidTarget.number} senilai ${formatRupiah(voidTarget.total)} akan diubah menjadi batal dan stok yang terpakai akan dikembalikan.`
    : ""}
  confirmLabel="Batalkan transaksi"
  cancelLabel="Kembali"
  danger={true}
  busy={voidBusy}
  withReason={true}
  reasonLabel="Alasan pembatalan (opsional)"
  onconfirm={handleVoidConfirm}
  oncancel={() => {
    if (!voidBusy) voidTarget = null;
  }}
/>

<style>
  .riwayat-page {
    --riwayat-hairline: 0.5px;
    --riwayat-line: var(--border);
    --riwayat-well: var(--bg-app);
    --riwayat-well-focus: var(--bg-hover);
    --riwayat-focus-ring: var(--focus-ring, var(--text-muted));
    --riwayat-control-h: 36px;
    --riwayat-row-h: 38px;
    --riwayat-text-field: var(--text-sm);
    --riwayat-btn-page-bg: var(--bg-surface);
    --riwayat-btn-page-hover: var(--bg-subtle);
    --riwayat-btn-card-bg: var(--bg-surface);
    --riwayat-btn-card-hover: var(--bg-subtle);
    --riwayat-shadow-button:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --riwayat-shadow-toggle: var(--riwayat-shadow-button);
    --riwayat-shadow-card:
      0 0 0 1px color-mix(in srgb, var(--text-primary) 7%, transparent),
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 3px 4px -2px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --riwayat-shadow-table:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent);
    --riwayat-shadow-badge:
      0 1px 2px 0 color-mix(in srgb, currentColor 16%, transparent),
      0 0 0 1px color-mix(in srgb, currentColor 14%, transparent);

    max-width: 1200px;
    gap: var(--space-6);
    padding: var(--space-6) var(--space-5) var(--space-8);
  }

  :global(:root[data-theme="gelap"]) .riwayat-page,
  :global(:root[data-theme="malam"]) .riwayat-page {
    --riwayat-well: var(--bg-subtle);
    --riwayat-well-focus: var(--bg-hover);
    --riwayat-btn-page-bg: var(--bg-subtle);
    --riwayat-btn-page-hover: var(--bg-hover);
    --riwayat-btn-card-bg: var(--bg-hover);
    --riwayat-btn-card-hover: var(--bg-active);
    --riwayat-shadow-button:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm);
    --riwayat-shadow-toggle: var(--riwayat-shadow-button);
    --riwayat-shadow-card:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm),
      0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
    --riwayat-shadow-table: var(--shadow-sm);
    --riwayat-shadow-badge:
      0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
      var(--shadow-sm);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .riwayat-page {
      --riwayat-well: var(--bg-subtle);
      --riwayat-well-focus: var(--bg-hover);
      --riwayat-btn-page-bg: var(--bg-subtle);
      --riwayat-btn-page-hover: var(--bg-hover);
      --riwayat-btn-card-bg: var(--bg-hover);
      --riwayat-btn-card-hover: var(--bg-active);
      --riwayat-shadow-button:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm);
      --riwayat-shadow-toggle: var(--riwayat-shadow-button);
      --riwayat-shadow-card:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm),
        0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
      --riwayat-shadow-table: var(--shadow-sm);
      --riwayat-shadow-badge:
        0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
        var(--shadow-sm);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .riwayat-page {
      --riwayat-control-h: 44px;
      --riwayat-row-h: 44px;
      padding: var(--space-5);
      gap: var(--space-4);
    }
  }

  @media (pointer: coarse), screen and (max-width: 47.99rem) {
    .riwayat-page {
      --riwayat-text-field: 16px;
    }
  }

  @keyframes riwayat-enter {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .riwayat-page {
      animation: riwayat-enter 240ms var(--ease-out);
    }
  }

  .riwayat-page .page-title {
    font-size: var(--text-xl);
    line-height: 28px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
  }

  .riwayat-page .page-subtitle {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-top: 4px;
  }

  .tactile-btn,
  .tactile-btn-card {
    min-height: var(--riwayat-control-h);
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    letter-spacing: -0.01em;
    box-shadow: var(--riwayat-shadow-button);
    transition:
      background-color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .tactile-btn {
    background: var(--riwayat-btn-page-bg);
    color: var(--text-primary);
  }

  .tactile-btn-card {
    background: var(--riwayat-btn-card-bg);
  }

  .tactile-btn-card.btn-danger-outline {
    color: var(--danger);
  }

  @media (hover: hover) and (pointer: fine) {
    .tactile-btn:hover:not(:disabled) {
      background: var(--riwayat-btn-page-hover);
    }

    .tactile-btn-card:hover:not(:disabled) {
      background: var(--riwayat-btn-card-hover);
    }

    .tactile-btn-card.btn-danger-outline:hover:not(:disabled) {
      background: var(--danger-soft);
    }
  }

  .tactile-btn:active:not(:disabled),
  .tactile-btn-card:active:not(:disabled) {
    transform: scale(0.97);
  }

  .tactile-btn:focus-visible,
  .tactile-btn-card:focus-visible {
    outline: 2px solid var(--riwayat-focus-ring);
    outline-offset: 2px;
  }

  .filter-card {
    padding: var(--space-4);
    border: none;
    border-radius: var(--radius-md);
    box-shadow: var(--riwayat-shadow-card);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .filter-grid {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-3);
  }

  .filter-grid .field {
    flex: 1 1 155px;
    min-width: 140px;
    gap: 6px;
  }

  .filter-grid .field-label {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .well-input {
    min-height: var(--riwayat-control-h);
    height: var(--riwayat-control-h);
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: var(--riwayat-well);
    color: var(--text-primary);
    font-size: var(--riwayat-text-field);
    line-height: 20px;
    font-weight: 500;
    transition:
      background-color 150ms var(--ease-out),
      box-shadow 150ms var(--ease-out);
  }

  .well-input:focus {
    background: var(--riwayat-well-focus);
    outline: none;
    box-shadow: 0 0 0 2px var(--riwayat-focus-ring);
  }

  .well-input[aria-invalid="true"] {
    box-shadow: 0 0 0 1px var(--danger);
  }

  .well-input[aria-invalid="true"]:focus {
    box-shadow: 0 0 0 2px var(--riwayat-focus-ring);
  }

  .segmented-track {
    display: inline-grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    align-items: center;
    height: var(--riwayat-control-h);
    padding: 4px;
    gap: 4px;
    border-radius: var(--radius-full);
    background: var(--riwayat-well);
    margin-left: auto;
    max-width: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .segmented-track::-webkit-scrollbar {
    display: none;
  }

  .segmented-option {
    height: calc(var(--riwayat-control-h) - 8px);
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-full);
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    letter-spacing: -0.01em;
    white-space: nowrap;
    transition:
      color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .segmented-option:hover:not(.active) {
      color: var(--text-primary);
    }
  }

  .segmented-track {
    --seg-indicator-bg: var(--riwayat-btn-card-bg);
    --seg-indicator-shadow: var(--riwayat-shadow-toggle);
  }

  .segmented-option.active {
    color: var(--text-primary);
  }

  .segmented-option:active {
    transform: scale(0.97);
  }

  .segmented-option:focus-visible {
    outline: 2px solid var(--riwayat-focus-ring);
    outline-offset: 2px;
  }

  .filter-error {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    line-height: 16px;
    font-weight: 500;
    color: var(--danger);
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .split-view {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(300px, 1fr);
    gap: var(--space-4);
    align-items: start;
  }

  .table-column {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .riwayat-page .table-wrap {
    border: var(--riwayat-hairline) solid var(--riwayat-line);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--riwayat-shadow-table);
  }

  .trx-table th {
    height: var(--riwayat-row-h);
    padding: 9px 14px;
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    text-align: left;
    border-bottom: var(--riwayat-hairline) solid var(--riwayat-line);
  }

  .trx-table td {
    min-height: var(--riwayat-row-h);
    padding: 9px 14px;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    text-align: left;
    vertical-align: middle;
    border-bottom: var(--riwayat-hairline) solid var(--riwayat-line);
    transition: background-color 150ms var(--ease-out);
  }

  .trx-table th + th,
  .trx-table td + td {
    border-left: var(--riwayat-hairline) solid var(--riwayat-line);
  }

  .trx-table tbody tr:last-child td {
    border-bottom: none;
  }

  @media (hover: hover) and (pointer: fine) {
    .trx-table tbody tr.clickable:hover:not(.selected) td {
      background: var(--bg-subtle);
    }
  }

  .trx-table tbody tr.selected td {
    background: var(--bg-hover);
  }

  .trx-table tbody tr.row-inactive td {
    opacity: 0.68;
  }

  .trx-main-cell {
    min-width: 0;
  }

  .trx-row-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .trx-select-btn {
    background: transparent;
    border: none;
    padding: 2px;
    margin: -2px;
    font-weight: 500;
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-primary);
    text-align: start;
    white-space: nowrap;
    border-radius: var(--radius-sm);
    transition: color 150ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .trx-select-btn:hover {
      color: var(--accent);
    }
  }

  .trx-select-btn:focus-visible {
    outline: 2px solid var(--riwayat-focus-ring);
    outline-offset: 2px;
  }

  .trx-time {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .cell-truncate {
    display: inline-block;
    max-width: 24ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: bottom;
  }

  .status-dot-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
  }

  .status-dot-label.is-success {
    color: var(--success);
  }

  .status-dot-label.is-danger {
    color: var(--danger);
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background: currentColor;
    flex-shrink: 0;
  }

  .mobile-only-status,
  .trx-mobile-meta {
    display: none;
  }

  .skeleton-row td {
    height: 52px;
  }

  .skeleton-bar {
    display: inline-block;
    height: 12px;
    border-radius: var(--radius-sm);
    background: var(--riwayat-well);
  }

  .skeleton-bar.w-code { width: 120px; }
  .skeleton-bar.w-name { width: 110px; }
  .skeleton-bar.w-sm { width: 64px; }

  @media (prefers-reduced-motion: no-preference) {
    .skeleton-bar {
      animation: riwayat-pulse 1.2s ease-in-out infinite alternate;
    }
  }

  @keyframes riwayat-pulse {
    from { opacity: 0.55; }
    to { opacity: 1; }
  }

  .table-pager {
    margin-top: 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .pager-count {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-secondary);
  }

  .pager-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .wrap-word {
    overflow-wrap: break-word;
    word-break: normal;
  }

  .detail-panel {
    padding: var(--space-5);
    border: none;
    border-radius: var(--radius-md);
    box-shadow: var(--riwayat-shadow-card);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    position: sticky;
    top: var(--space-4);
    min-width: 0;
  }

  .detail-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding-bottom: var(--space-3);
    border-bottom: var(--riwayat-hairline) solid var(--riwayat-line);
  }

  .detail-head-info {
    min-width: 0;
  }

  .detail-number {
    font-weight: 500;
    font-size: var(--text-base);
    line-height: 24px;
    color: var(--text-primary);
  }

  .detail-date {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .tactile-badge {
    height: 20px;
    padding: 0 8px;
    border: none;
    font-size: var(--text-xs);
    line-height: 20px;
    font-weight: 500;
    box-shadow: var(--riwayat-shadow-badge);
  }

  .detail-meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .meta-row {
    display: flex;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .meta-label {
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .meta-value {
    min-width: 0;
    text-align: end;
    color: var(--text-primary);
  }

  .section-label {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-bottom: var(--space-2);
  }

  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .item-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    padding: 8px 0;
    border-bottom: var(--riwayat-hairline) solid var(--riwayat-line);
  }

  .item-row:last-child {
    border-bottom: none;
  }

  .item-info {
    min-width: 0;
  }

  .item-name {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .item-sub {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-muted);
  }

  .item-total {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .empty-items {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-muted);
  }

  .detail-totals {
    border-top: var(--riwayat-hairline) solid var(--riwayat-line);
    padding-top: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-secondary);
  }

  .tot-row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .tot-emphasis {
    color: var(--text-primary);
  }

  .detail-actions {
    padding-top: var(--space-2);
    display: flex;
    justify-content: flex-end;
  }

  @media (max-width: 960px) {
    .split-view {
      grid-template-columns: 1fr;
    }
    .detail-panel {
      position: static;
    }
  }

  @media (max-width: 720px) {
    .segmented-track {
      margin-left: 0;
      width: 100%;
    }

    .segmented-option {
      flex: 1;
      text-align: center;
    }
  }

  @media (max-width: 600px) {
    .riwayat-page .page-header .tactile-btn {
      width: 100%;
    }

    .col-desktop {
      display: none;
    }

    .mobile-only-status {
      display: inline-flex;
    }

    .trx-mobile-meta {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;
      margin-top: 6px;
      font-size: var(--text-sm);
      line-height: 20px;
      color: var(--text-secondary);
    }

    .mobile-total {
      color: var(--text-primary);
    }

    .meta-value {
      text-align: start;
    }

    .detail-actions .tactile-btn-card {
      width: 100%;
    }

    .table-pager {
      flex-direction: column;
      align-items: stretch;
    }

    .pager-actions {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }
  }
</style>
