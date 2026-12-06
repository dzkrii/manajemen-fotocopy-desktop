<script lang="ts">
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
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  let dateFrom = $state(todayLocalISO());
  let dateTo = $state(todayLocalISO());
  let statusFilter = $state<TransactionStatus | "">("");

  let transactions = $state<Transaction[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);

  let selectedId = $state<string | null>(null);
  let selectedDetail = $state<Transaction | null>(null);
  let detailLoading = $state(false);
  let detailError = $state<string | null>(null);

  let voidTarget = $state<Transaction | null>(null);
  let voidBusy = $state(false);

  async function loadTransactions() {
    loading = true;
    error = null;
    try {
      const list = await api.transactionsList({
        dateFrom: dateFrom || undefined,
        dateTo: dateTo || undefined,
        status: statusFilter || undefined,
      });
      transactions = list;

      if (list.length === 0) {
        selectedId = null;
        selectedDetail = null;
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

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Riwayat Transaksi</h1>
      <p class="page-subtitle">Daftar transaksi kasir, rincian item, dan pembatalan (void)</p>
    </div>
    <button type="button" class="btn btn-secondary btn-sm" onclick={loadTransactions} disabled={loading}>
      <Icon name="refresh" size={14} />
      Muat Ulang
    </button>
  </header>

  <section class="card filter-card" aria-label="Filter riwayat transaksi">
    <div class="filter-grid">
      <label class="field">
        <span class="field-label">Dari Tanggal</span>
        <input type="date" class="input" bind:value={dateFrom} onchange={loadTransactions} />
      </label>
      <label class="field">
        <span class="field-label">Sampai Tanggal</span>
        <input type="date" class="input" bind:value={dateTo} onchange={loadTransactions} />
      </label>
      <label class="field">
        <span class="field-label">Status</span>
        <select class="select" bind:value={statusFilter} onchange={loadTransactions}>
          <option value="">Semua Status</option>
          <option value="selesai">Selesai</option>
          <option value="batal">Batal</option>
        </select>
      </label>
      <div class="quick-range">
        <button type="button" class="btn btn-secondary btn-sm" onclick={() => applyQuickRange(0)}>
          Hari Ini
        </button>
        <button type="button" class="btn btn-secondary btn-sm" onclick={() => applyQuickRange(6)}>
          7 Hari
        </button>
        <button type="button" class="btn btn-secondary btn-sm" onclick={() => applyQuickRange("all")}>
          Semua
        </button>
      </div>
    </div>
  </section>

  {#if error}
    <ErrorBanner message={error} onretry={loadTransactions} />
  {:else if loading}
    <div class="card state-box">Memuat riwayat transaksi...</div>
  {:else if transactions.length === 0}
    <EmptyState
      title="Belum ada transaksi"
      description="Tidak ada transaksi yang sesuai dengan rentang tanggal atau filter status ini."
    >
      {#snippet action()}
        <button type="button" class="btn btn-secondary btn-sm" onclick={() => applyQuickRange("all")}>
          Tampilkan Semua Transaksi
        </button>
      {/snippet}
    </EmptyState>
  {:else}
    <div class="split-view">
      <div class="table-wrap">
        <table class="table">
          <thead>
            <tr>
              <th>Nomor & Waktu</th>
              <th>Pelanggan</th>
              <th>Metode</th>
              <th class="num-col">Total</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {#each transactions as trx (trx.id)}
              <tr
                class={["clickable", selectedId === trx.id && "selected"]}
                onclick={() => selectTransaction(trx.id)}
              >
                <td>
                  <div class="mono trx-num">{trx.number}</div>
                  <div class="trx-time tabular">{formatDateTime(trx.createdAt)}</div>
                </td>
                <td class="wrap-anywhere">
                  {trx.customerName || "Pelanggan Umum"}
                </td>
                <td>{paymentMethodLabel(trx.paymentMethod)}</td>
                <td class="num-col">
                  <strong>{formatRupiah(trx.total)}</strong>
                </td>
                <td>
                  <span
                    class={["badge", trx.status === "selesai" ? "badge-success" : "badge-danger"]}
                  >
                    {statusLabel(trx.status)}
                  </span>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      <aside class="card detail-panel" aria-label="Detail transaksi">
        {#if detailLoading}
          <div class="state-box">Memuat rincian transaksi...</div>
        {:else if detailError}
          <ErrorBanner message={detailError} />
        {:else if selectedDetail}
          <div class="detail-head">
            <div>
              <div class="mono detail-number">{selectedDetail.number}</div>
              <div class="detail-date tabular">{formatDateTime(selectedDetail.createdAt)}</div>
            </div>
            <span
              class={[
                "badge",
                selectedDetail.status === "selesai" ? "badge-success" : "badge-danger",
              ]}
            >
              {statusLabel(selectedDetail.status)}
            </span>
          </div>

          <div class="detail-meta">
            <div class="meta-row">
              <span class="meta-label">Pelanggan</span>
              <span class="wrap-anywhere">{selectedDetail.customerName || "Pelanggan Umum"}</span>
            </div>
            <div class="meta-row">
              <span class="meta-label">Metode Bayar</span>
              <span>{paymentMethodLabel(selectedDetail.paymentMethod)}</span>
            </div>
            {#if selectedDetail.note}
              <div class="meta-row">
                <span class="meta-label">Catatan</span>
                <span class="wrap-anywhere">{selectedDetail.note}</span>
              </div>
            {/if}
          </div>

          <div class="detail-items">
            <h3 class="section-label">Daftar Layanan</h3>
            {#if selectedDetail.items && selectedDetail.items.length > 0}
              <ul class="item-list">
                {#each selectedDetail.items as item (item.id)}
                  <li class="item-row">
                    <div class="item-info">
                      <div class="item-name wrap-anywhere">{item.nameSnapshot}</div>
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
            <div class="tot-row">
              <span>Total</span>
              <strong>{formatRupiah(selectedDetail.total)}</strong>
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
                class="btn btn-danger-outline"
                onclick={() => (voidTarget = selectedDetail)}
              >
                Batalkan Transaksi (Void)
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
  title="Batalkan Transaksi?"
  message={voidTarget
    ? `Transaksi ${voidTarget.number} senilai ${formatRupiah(voidTarget.total)} akan diubah menjadi BATAL dan stok yang terpakai akan dikembalikan.`
    : ""}
  confirmLabel="Ya, Batalkan Transaksi"
  cancelLabel="Kembali"
  danger={true}
  busy={voidBusy}
  withReason={true}
  reasonLabel="Alasan pembatalan (opsional)"
  onconfirm={handleVoidConfirm}
  oncancel={() => (voidTarget = null)}
/>

<style>
  .filter-card {
    padding: var(--space-4);
  }

  .filter-grid {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-3);
  }

  .filter-grid .field {
    min-width: 155px;
  }

  .quick-range {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-left: auto;
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .split-view {
    display: grid;
    grid-template-columns: minmax(0, 1.35fr) minmax(320px, 1fr);
    gap: var(--space-4);
    align-items: start;
  }

  .trx-num {
    font-weight: 700;
    font-size: var(--text-xs);
    color: var(--text-primary);
  }

  .trx-time {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }

  .detail-panel {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    position: sticky;
    top: var(--space-4);
  }

  .detail-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
    padding-bottom: var(--space-3);
    border-bottom: 1px solid var(--border);
  }

  .detail-number {
    font-weight: 700;
    font-size: var(--text-base);
  }

  .detail-date {
    font-size: var(--text-xs);
    color: var(--text-muted);
    margin-top: 2px;
  }

  .detail-meta {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-sm);
  }

  .meta-row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .meta-label {
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .section-label {
    font-size: var(--text-xs);
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
    margin-bottom: var(--space-2);
  }

  .item-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .item-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }

  .item-row:last-child {
    border-bottom: none;
  }

  .item-info {
    min-width: 0;
  }

  .item-name {
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .item-sub {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .item-total {
    font-size: var(--text-sm);
    font-weight: 700;
    white-space: nowrap;
  }

  .empty-items {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .detail-totals {
    border-top: 1px solid var(--border);
    padding-top: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-sm);
  }

  .tot-row {
    display: flex;
    justify-content: space-between;
    gap: var(--space-2);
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
</style>
