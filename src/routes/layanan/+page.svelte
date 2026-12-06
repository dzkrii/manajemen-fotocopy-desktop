<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type {
    PriceTierInput,
    Service,
    ServiceCategory,
    ServiceUnit,
    StockItem,
    StockUsageInput,
  } from "$lib/types";
  import {
    SERVICE_CATEGORIES,
    SERVICE_UNITS,
    categoryLabel,
    extractErrorMessage,
    formatQty,
    formatRupiah,
  } from "$lib/utils/format";
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  let services = $state<Service[]>([]);
  let stockItems = $state<StockItem[]>([]);
  let includeInactive = $state(true);
  let searchQuery = $state("");

  let loading = $state(true);
  let error = $state<string | null>(null);

  // Modal form state
  let formOpen = $state(false);
  let editingId = $state<string | undefined>(undefined);
  let formName = $state("");
  let formCategory = $state<ServiceCategory>("fotocopy");
  let formUnit = $state<ServiceUnit>("lembar");
  let formPrice = $state(0);
  let formActive = $state(true);
  let formTiers = $state<PriceTierInput[]>([]);
  let formUsage = $state<StockUsageInput[]>([]);
  let formError = $state<string | null>(null);
  let saving = $state(false);

  // Delete dialog state
  let deleteTarget = $state<Service | null>(null);
  let deleteBusy = $state(false);

  const stockMap = $derived(new Map(stockItems.map((s) => [s.id, s])));

  const filteredServices = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return services;
    return services.filter(
      (s) =>
        s.name.toLowerCase().includes(q) ||
        categoryLabel(s.category).toLowerCase().includes(q) ||
        s.unit.toLowerCase().includes(q),
    );
  });

  async function loadData() {
    loading = true;
    error = null;
    try {
      const [srvList, stkList] = await Promise.all([
        api.servicesList(includeInactive),
        api.stockList(),
      ]);
      services = srvList;
      stockItems = stkList;
    } catch (err) {
      error = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    loadData();
  });

  function openCreate() {
    editingId = undefined;
    formName = "";
    formCategory = "fotocopy";
    formUnit = "lembar";
    formPrice = 500;
    formActive = true;
    formTiers = [];
    formUsage = [];
    formError = null;
    formOpen = true;
  }

  function openEdit(service: Service) {
    editingId = service.id;
    formName = service.name;
    formCategory = service.category;
    formUnit = service.unit;
    formPrice = service.price;
    formActive = Boolean(service.active);
    formTiers = service.tiers.map((t) => ({ minQty: t.minQty, price: t.price }));
    formUsage = service.stockUsage.map((u) => ({
      stockItemId: u.stockItemId,
      qtyPerUnit: u.qtyPerUnit,
    }));
    formError = null;
    formOpen = true;
  }

  function addTierRow() {
    const lastMin = formTiers.length > 0 ? formTiers[formTiers.length - 1].minQty : 0;
    formTiers = [...formTiers, { minQty: Math.max(10, lastMin + 50), price: formPrice }];
  }

  function removeTierRow(index: number) {
    formTiers = formTiers.filter((_, i) => i !== index);
  }

  function addUsageRow() {
    const usedIds = new Set(formUsage.map((u) => u.stockItemId));
    const available = stockItems.find((s) => !usedIds.has(s.id)) ?? stockItems[0];
    if (!available) {
      toast.info("Belum ada item stok", "Tambahkan barang di menu Stok terlebih dahulu.");
      return;
    }
    formUsage = [...formUsage, { stockItemId: available.id, qtyPerUnit: 1 }];
  }

  function removeUsageRow(index: number) {
    formUsage = formUsage.filter((_, i) => i !== index);
  }

  async function handleSave(e: Event) {
    e.preventDefault();
    formError = null;

    if (!formName.trim()) {
      formError = "Nama layanan wajib diisi.";
      return;
    }
    if (!Number.isFinite(formPrice) || formPrice < 0) {
      formError = "Harga dasar harus 0 atau lebih.";
      return;
    }

    const seenTierQty = new Set<number>();
    for (const tier of formTiers) {
      if (!Number.isFinite(tier.minQty) || tier.minQty < 2) {
        formError = "Minimal qty tier grosir harus minimal 2.";
        return;
      }
      if (!Number.isFinite(tier.price) || tier.price < 0) {
        formError = "Harga tier tidak boleh negatif.";
        return;
      }
      if (seenTierQty.has(Math.round(tier.minQty))) {
        formError = `Duplikat minimal qty tier (${tier.minQty}).`;
        return;
      }
      seenTierQty.add(Math.round(tier.minQty));
    }

    for (const usage of formUsage) {
      if (!usage.stockItemId) {
        formError = "Pilih barang stok pada pemakaian stok.";
        return;
      }
      if (!Number.isFinite(usage.qtyPerUnit) || usage.qtyPerUnit <= 0) {
        formError = "Qty pemakaian stok per unit harus lebih dari 0.";
        return;
      }
    }

    saving = true;
    try {
      const saved = await api.serviceSave({
        id: editingId,
        name: formName.trim(),
        category: formCategory,
        unit: formUnit,
        price: Math.round(formPrice),
        active: formActive,
        tiers: formTiers.map((t) => ({
          minQty: Math.round(t.minQty),
          price: Math.round(t.price),
        })),
        stockUsage: formUsage.map((u) => ({
          stockItemId: u.stockItemId,
          qtyPerUnit: Number(u.qtyPerUnit),
        })),
      });
      toast.success(
        editingId ? "Layanan diperbarui" : "Layanan ditambahkan",
        saved.name,
      );
      formOpen = false;
      await loadData();
    } catch (err) {
      formError = extractErrorMessage(err);
    } finally {
      saving = false;
    }
  }

  async function handleDeleteConfirm() {
    if (!deleteTarget) return;
    deleteBusy = true;
    try {
      await api.serviceDelete(deleteTarget.id);
      toast.success("Layanan dihapus", deleteTarget.name);
      deleteTarget = null;
      await loadData();
    } catch (err) {
      toast.error("Gagal menghapus layanan", extractErrorMessage(err));
    } finally {
      deleteBusy = false;
    }
  }
</script>

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Layanan & Harga</h1>
      <p class="page-subtitle">Atur tarif dasar, tier harga grosir, dan pemakaian stok otomatis</p>
    </div>
    <button type="button" class="btn btn-primary" onclick={openCreate}>
      <Icon name="plus" size={16} />
      Tambah Layanan
    </button>
  </header>

  <section class="card toolbar">
    <div class="search-wrap">
      <Icon name="search" size={16} />
      <input
        type="search"
        class="input"
        placeholder="Cari nama layanan atau kategori..."
        aria-label="Cari layanan"
        bind:value={searchQuery}
      />
    </div>
    <label class="checkbox-label">
      <input
        type="checkbox"
        bind:checked={includeInactive}
        onchange={loadData}
      />
      <span>Tampilkan layanan nonaktif</span>
    </label>
  </section>

  {#if error}
    <ErrorBanner message={error} onretry={loadData} />
  {:else if loading}
    <div class="card state-box">Memuat daftar layanan...</div>
  {:else if filteredServices.length === 0}
    <EmptyState
      title="Belum ada layanan"
      description={searchQuery
        ? "Tidak ada layanan yang cocok dengan kata kunci pencarian."
        : "Tambahkan layanan pertama seperti Fotocopy A4, Print Warna, atau Jilid."}
    >
      {#snippet action()}
        {#if searchQuery}
          <button type="button" class="btn btn-secondary btn-sm" onclick={() => (searchQuery = "")}>
            Reset Pencarian
          </button>
        {:else}
          <button type="button" class="btn btn-primary btn-sm" onclick={openCreate}>
            Tambah Layanan
          </button>
        {/if}
      {/snippet}
    </EmptyState>
  {:else}
    <div class="table-wrap">
      <table class="table">
        <thead>
          <tr>
            <th>Layanan</th>
            <th>Kategori</th>
            <th class="num-col">Harga Dasar</th>
            <th>Tier Grosir</th>
            <th>Pemakaian Stok</th>
            <th>Status</th>
            <th class="actions-col">Aksi</th>
          </tr>
        </thead>
        <tbody>
          {#each filteredServices as srv (srv.id)}
            <tr>
              <td class="srv-col">
                <div class="srv-name wrap-anywhere">{srv.name}</div>
                <div class="srv-unit">per {srv.unit}</div>
              </td>
              <td>
                <span class="badge badge-neutral">{categoryLabel(srv.category)}</span>
              </td>
              <td class="num-col">
                <strong>{formatRupiah(srv.price)}</strong>
              </td>
              <td>
                {#if srv.tiers.length === 0}
                  <span class="text-muted">-</span>
                {:else}
                  <div class="chip-col">
                    {#each srv.tiers as tier (tier.id)}
                      <span class="badge badge-accent tabular">
                        ≥{tier.minQty}: {formatRupiah(tier.price)}
                      </span>
                    {/each}
                  </div>
                {/if}
              </td>
              <td class="usage-col">
                {#if srv.stockUsage.length === 0}
                  <span class="text-muted">-</span>
                {:else}
                  <div class="chip-col">
                    {#each srv.stockUsage as usage (usage.id)}
                      {@const stk = stockMap.get(usage.stockItemId)}
                      <span class="badge badge-neutral usage-chip tabular">
                        {stk ? stk.name : "Stok"} × {formatQty(usage.qtyPerUnit)}
                      </span>
                    {/each}
                  </div>
                {/if}
              </td>
              <td>
                <span class={["badge", srv.active ? "badge-success" : "badge-neutral"]}>
                  {srv.active ? "Aktif" : "Nonaktif"}
                </span>
              </td>
              <td class="actions-col">
                <div class="row-actions">
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    onclick={() => openEdit(srv)}
                  >
                    <Icon name="edit" size={14} />
                    Ubah
                  </button>
                  <button
                    type="button"
                    class="btn btn-danger-outline btn-sm"
                    onclick={() => (deleteTarget = srv)}
                  >
                    <Icon name="trash" size={14} />
                    Hapus
                  </button>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<Modal
  open={formOpen}
  title={editingId ? "Ubah Layanan" : "Tambah Layanan Baru"}
  onclose={() => (formOpen = false)}
  width="640px"
>
  <form id="service-form" class="form-stack" onsubmit={handleSave}>
    <label class="field">
      <span class="field-label">Nama Layanan</span>
      <input
        type="text"
        class="input"
        placeholder="Contoh: Fotocopy A4 Hitam Putih"
        bind:value={formName}
        required
      />
    </label>

    <div class="form-row-3">
      <label class="field">
        <span class="field-label">Kategori</span>
        <select class="select" bind:value={formCategory}>
          {#each SERVICE_CATEGORIES as cat (cat.value)}
            <option value={cat.value}>{cat.label}</option>
          {/each}
        </select>
      </label>

      <label class="field">
        <span class="field-label">Satuan</span>
        <select class="select" bind:value={formUnit}>
          {#each SERVICE_UNITS as u (u.value)}
            <option value={u.value}>{u.label}</option>
          {/each}
        </select>
      </label>

      <label class="field">
        <span class="field-label">Harga Dasar (Rp)</span>
        <input type="number" min="0" step="50" class="input tabular" bind:value={formPrice} required />
      </label>
    </div>

    <label class="checkbox-label">
      <input type="checkbox" bind:checked={formActive} />
      <span>Layanan aktif dan tampil di Kasir</span>
    </label>

    <div class="sub-section">
      <div class="sub-head">
        <div>
          <h3 class="sub-title">Tier Harga Grosir (Opsional)</h3>
          <p class="sub-desc">Otomatis berlaku bila jumlah pesanan mencapai minimal qty.</p>
        </div>
        <button type="button" class="btn btn-secondary btn-sm" onclick={addTierRow}>
          <Icon name="plus" size={14} />
          Tambah Tier
        </button>
      </div>

      {#if formTiers.length > 0}
        <div class="sub-list">
          {#each formTiers as tier, i (i)}
            <div class="sub-row">
              <label class="field">
                <span class="field-label">Min. Qty</span>
                <input
                  type="number"
                  min="2"
                  step="1"
                  class="input tabular"
                  bind:value={tier.minQty}
                />
              </label>
              <label class="field">
                <span class="field-label">Harga Satuan (Rp)</span>
                <input
                  type="number"
                  min="0"
                  step="50"
                  class="input tabular"
                  bind:value={tier.price}
                />
              </label>
              <button
                type="button"
                class="btn btn-ghost btn-sm remove-sub"
                aria-label="Hapus tier"
                onclick={() => removeTierRow(i)}
              >
                <Icon name="trash" size={15} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <div class="sub-section">
      <div class="sub-head">
        <div>
          <h3 class="sub-title">Pemakaian Stok Otomatis (Opsional)</h3>
          <p class="sub-desc">Stok barang akan berkurang otomatis setiap transaksi layanan ini.</p>
        </div>
        <button type="button" class="btn btn-secondary btn-sm" onclick={addUsageRow}>
          <Icon name="plus" size={14} />
          Tambah Pemakaian
        </button>
      </div>

      {#if formUsage.length > 0}
        <div class="sub-list">
          {#each formUsage as usage, i (i)}
            <div class="sub-row">
              <label class="field">
                <span class="field-label">Item Stok</span>
                <select class="select" bind:value={usage.stockItemId}>
                  {#each stockItems as stk (stk.id)}
                    <option value={stk.id}>{stk.name} ({stk.unit})</option>
                  {/each}
                </select>
              </label>
              <label class="field">
                <span class="field-label">Qty per 1 {formUnit}</span>
                <input
                  type="number"
                  min="0.0001"
                  step="any"
                  class="input tabular"
                  bind:value={usage.qtyPerUnit}
                />
              </label>
              <button
                type="button"
                class="btn btn-ghost btn-sm remove-sub"
                aria-label="Hapus pemakaian stok"
                onclick={() => removeUsageRow(i)}
              >
                <Icon name="trash" size={15} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    {#if formError}
      <ErrorBanner message={formError} />
    {/if}
  </form>

  {#snippet footer()}
    <button
      type="button"
      class="btn btn-secondary"
      onclick={() => (formOpen = false)}
      disabled={saving}
    >
      Batal
    </button>
    <button type="submit" form="service-form" class="btn btn-primary" disabled={saving}>
      {saving ? "Menyimpan..." : "Simpan Layanan"}
    </button>
  {/snippet}
</Modal>

<ConfirmDialog
  open={Boolean(deleteTarget)}
  title="Hapus Layanan?"
  message={deleteTarget
    ? `Layanan "${deleteTarget.name}" akan dihapus dari daftar aktif. Transaksi lama tetap aman tersimpan.`
    : ""}
  confirmLabel="Ya, Hapus"
  danger={true}
  busy={deleteBusy}
  onconfirm={handleDeleteConfirm}
  oncancel={() => (deleteTarget = null)}
/>

<style>
  .toolbar {
    padding: var(--space-3) var(--space-4);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .search-wrap {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1;
    min-width: 220px;
    max-width: 420px;
    color: var(--text-muted);
  }

  .checkbox-label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: var(--text-sm);
    color: var(--text-secondary);
    cursor: pointer;
    user-select: none;
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .srv-col {
    min-width: 170px;
    max-width: 240px;
  }

  .srv-name {
    font-weight: 600;
  }

  .srv-unit {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .usage-col {
    max-width: 230px;
  }

  .usage-chip {
    display: inline-block;
    max-width: 210px;
    white-space: normal;
    overflow-wrap: anywhere;
    text-align: left;
  }

  .text-muted {
    color: var(--text-muted);
  }

  .chip-col {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .actions-col {
    text-align: right;
    white-space: nowrap;
  }

  .row-actions {
    display: inline-flex;
    gap: 6px;
  }

  .form-stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .form-row-3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .sub-section {
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: var(--space-3);
    background: var(--bg-subtle);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .sub-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .sub-title {
    font-size: var(--text-sm);
    font-weight: 700;
  }

  .sub-desc {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .sub-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .sub-row {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: end;
  }

  .remove-sub {
    color: var(--danger);
    height: 36px;
  }

  @media (max-width: 600px) {
    .form-row-3,
    .sub-row {
      grid-template-columns: 1fr;
    }
  }
</style>
