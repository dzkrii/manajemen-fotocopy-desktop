<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { StockItem, StockMovement, StockMovementType } from "$lib/types";
  import {
    extractErrorMessage,
    formatDateTime,
    formatQty,
    movementTypeLabel,
  } from "$lib/utils/format";
  import { toast } from "$lib/stores/toast.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  let items = $state<StockItem[]>([]);
  let movements = $state<StockMovement[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let movementsError = $state<string | null>(null);

  let searchQuery = $state("");
  let searchInputEl = $state<HTMLInputElement | null>(null);
  let onlyLowStock = $state(false);
  let movementFilterItemId = $state("");

  // Add/Edit item modal
  let itemModalOpen = $state(false);
  let editingId = $state<string | undefined>(undefined);
  let itemName = $state("");
  let itemUnit = $state("lembar");
  let itemQty = $state(0);
  let itemMinQty = $state(10);
  let itemFormError = $state<string | null>(null);
  let itemInvalidField = $state<string | null>(null);
  let itemFormEl = $state<HTMLFormElement | null>(null);
  let itemSaving = $state(false);

  // Stock move modal (in / out / adjust)
  let moveModalOpen = $state(false);
  let moveTarget = $state<StockItem | null>(null);
  let moveType = $state<StockMovementType>("in");
  let moveQty = $state(0);
  let moveNote = $state("");
  let moveError = $state<string | null>(null);
  let moveInvalidField = $state<string | null>(null);
  let moveFormEl = $state<HTMLFormElement | null>(null);
  let moveSaving = $state(false);

  // Delete confirm
  let deleteTarget = $state<StockItem | null>(null);
  let deleteBusy = $state(false);

  const itemMap = $derived(new Map(items.map((i) => [i.id, i])));
  const lowCount = $derived(items.filter((i) => i.isLow).length);

  const filteredItems = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return items.filter((item) => {
      if (onlyLowStock && !item.isLow) return false;
      if (!q) return true;
      return item.name.toLowerCase().includes(q) || item.unit.toLowerCase().includes(q);
    });
  });

  const movePreviewQty = $derived.by(() => {
    if (!moveTarget || !Number.isFinite(moveQty)) return null;
    if (moveType === "in") return moveTarget.qty + moveQty;
    if (moveType === "out") return moveTarget.qty - moveQty;
    return moveQty;
  });

  async function loadAll() {
    loading = true;
    error = null;
    movementsError = null;
    try {
      const [stockList, movList] = await Promise.all([
        api.stockList(),
        api.stockMovementsList(movementFilterItemId || undefined, 60),
      ]);
      items = stockList;
      movements = movList;
    } catch (err) {
      error = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  async function reloadMovements() {
    movementsError = null;
    try {
      movements = await api.stockMovementsList(movementFilterItemId || undefined, 60);
    } catch (err) {
      const msg = extractErrorMessage(err);
      movementsError = msg;
      toast.error("Gagal memuat riwayat stok", msg);
    }
  }

  onMount(() => {
    loadAll();
  });

  function openCreateItem() {
    editingId = undefined;
    itemName = "";
    itemUnit = "lembar";
    itemQty = 0;
    itemMinQty = 50;
    itemFormError = null;
    itemInvalidField = null;
    itemModalOpen = true;
  }

  function openEditItem(item: StockItem) {
    editingId = item.id;
    itemName = item.name;
    itemUnit = item.unit;
    itemQty = item.qty;
    itemMinQty = item.minQty;
    itemFormError = null;
    itemInvalidField = null;
    itemModalOpen = true;
  }

  function openMove(item: StockItem, type: StockMovementType) {
    moveTarget = item;
    moveType = type;
    moveQty = type === "adjust" ? item.qty : 1;
    moveNote = "";
    moveError = null;
    moveInvalidField = null;
    moveModalOpen = true;
  }

  function focusItemInvalid(fieldKey: string) {
    itemInvalidField = fieldKey;
    queueMicrotask(() => {
      itemFormEl?.querySelector<HTMLElement>(`[data-field="${fieldKey}"]`)?.focus();
    });
  }

  function focusMoveInvalid(fieldKey: string) {
    moveInvalidField = fieldKey;
    queueMicrotask(() => {
      moveFormEl?.querySelector<HTMLElement>(`[data-field="${fieldKey}"]`)?.focus();
    });
  }

  async function handleItemSave(e: Event) {
    e.preventDefault();
    if (itemSaving) return;
    itemFormError = null;
    itemInvalidField = null;

    if (!itemName.trim()) {
      itemFormError = "Isi nama barang terlebih dahulu.";
      focusItemInvalid("item-name");
      return;
    }
    if (!itemUnit.trim()) {
      itemFormError = "Isi satuan barang terlebih dahulu.";
      focusItemInvalid("item-unit");
      return;
    }
    if (!editingId && (!Number.isFinite(itemQty) || itemQty < 0)) {
      itemFormError = "Jumlah stok awal harus 0 atau lebih.";
      focusItemInvalid("item-qty");
      return;
    }
    if (!Number.isFinite(itemMinQty) || itemMinQty < 0) {
      itemFormError = "Batas minimum harus 0 atau lebih.";
      focusItemInvalid("item-min-qty");
      return;
    }

    itemSaving = true;
    try {
      const saved = await api.stockSave({
        id: editingId,
        name: itemName.trim(),
        unit: itemUnit.trim(),
        qty: Number(itemQty),
        minQty: Number(itemMinQty),
      });
      toast.success(
        editingId ? "Item stok diperbarui" : "Item stok ditambahkan",
        saved.name,
      );
      itemModalOpen = false;
      await loadAll();
    } catch (err) {
      itemFormError = extractErrorMessage(err);
    } finally {
      itemSaving = false;
    }
  }

  async function handleMoveSubmit(e: Event) {
    e.preventDefault();
    if (!moveTarget || moveSaving) return;
    moveError = null;
    moveInvalidField = null;

    if (!Number.isFinite(moveQty)) {
      moveError = "Isi jumlah pergerakan stok yang valid.";
      focusMoveInvalid("move-qty");
      return;
    }
    if (moveType !== "adjust" && moveQty <= 0) {
      moveError = "Isi jumlah lebih dari 0.";
      focusMoveInvalid("move-qty");
      return;
    }
    if (moveType === "adjust" && moveQty < 0) {
      moveError = "Isi stok fisik aktual 0 atau lebih.";
      focusMoveInvalid("move-qty");
      return;
    }

    moveSaving = true;
    try {
      const updated = await api.stockMove({
        stockItemId: moveTarget.id,
        type: moveType,
        qty: Number(moveQty),
        note: moveNote.trim() || undefined,
      });
      toast.success(
        `Stok "${updated.name}" diperbarui`,
        `Stok saat ini: ${formatQty(updated.qty)} ${updated.unit}`,
      );
      moveModalOpen = false;
      await loadAll();
    } catch (err) {
      moveError = extractErrorMessage(err);
    } finally {
      moveSaving = false;
    }
  }

  async function handleDeleteConfirm() {
    if (!deleteTarget) return;
    deleteBusy = true;
    try {
      await api.stockDelete(deleteTarget.id);
      toast.success("Item stok dihapus", deleteTarget.name);
      deleteTarget = null;
      await loadAll();
    } catch (err) {
      toast.error("Gagal menghapus item stok", extractErrorMessage(err));
    } finally {
      deleteBusy = false;
    }
  }
</script>

<svelte:head>
  <title>Stok Bahan &amp; ATK — {storeDisplayName}</title>
</svelte:head>

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Stok Bahan & ATK</h1>
      <p class="page-subtitle">Pantau stok kertas, toner, bahan jilid, dan riwayat pergerakan</p>
    </div>
    <button type="button" class="btn btn-primary" onclick={openCreateItem}>
      <Icon name="plus" size={16} />
      Tambah Item Stok
    </button>
  </header>

  {#if !loading && lowCount > 0}
    <div class="low-alert" role="region" aria-label="Peringatan stok menipis">
      <div class="low-alert-left">
        <Icon name="alert" size={18} />
        <span>
          Ada <strong class="tabular">{lowCount}</strong> item stok menipis (sama atau di bawah batas minimum).
        </span>
      </div>
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        aria-pressed={onlyLowStock}
        onclick={() => (onlyLowStock = !onlyLowStock)}
      >
        {onlyLowStock ? "Tampilkan Semua" : "Lihat Stok Menipis"}
      </button>
    </div>
  {/if}

  <section class="card toolbar">
    <div class="search-box">
      <Icon name="search" size={16} />
      <label class="sr-only" for="stok-search">Cari item stok</label>
      <input
        bind:this={searchInputEl}
        id="stok-search"
        type="text"
        class="search-input"
        placeholder="Cari nama barang atau satuan…"
        bind:value={searchQuery}
      />
      {#if searchQuery}
        <button
          type="button"
          class="search-clear"
          aria-label="Hapus pencarian"
          onclick={() => {
            searchQuery = "";
            searchInputEl?.focus();
          }}
        >
          <Icon name="close" size={14} />
        </button>
      {/if}
    </div>
    <label class="checkbox-label">
      <input type="checkbox" bind:checked={onlyLowStock} />
      <span>Hanya stok menipis</span>
    </label>
  </section>

  {#if error}
    <ErrorBanner message={error} onretry={loadAll} />
  {:else if loading}
    <div class="card state-box" role="status" aria-live="polite">Memuat daftar stok…</div>
  {:else if filteredItems.length === 0}
    {@const q = searchQuery.trim()}
    <EmptyState
      title={q && onlyLowStock
        ? `Tidak ada stok menipis untuk "${q}"`
        : q
          ? `Tidak ada hasil untuk "${q}"`
          : onlyLowStock
            ? "Tidak ada stok menipis"
            : "Belum ada item stok"}
      description={q
        ? "Coba kata kunci lain atau reset filter untuk melihat semua barang."
        : onlyLowStock
          ? "Semua barang stok saat ini berada di atas batas minimum."
          : "Tambahkan item stok pertama seperti Kertas A4, Toner, atau Spiral Kawat."}
    >
      {#snippet action()}
        {#if q || onlyLowStock}
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            onclick={() => {
              searchQuery = "";
              onlyLowStock = false;
            }}
          >
            Reset Filter
          </button>
        {:else}
          <button type="button" class="btn btn-primary btn-sm" onclick={openCreateItem}>
            Tambah Item Stok
          </button>
        {/if}
      {/snippet}
    </EmptyState>
  {:else}
    <div class="table-wrap" role="region" aria-label="Tabel daftar stok barang">
      <table class="table">
        <caption class="sr-only">Daftar stok barang dan batas minimum</caption>
        <thead>
          <tr>
            <th scope="col">Nama Barang</th>
            <th scope="col" class="num-col">Stok Saat Ini</th>
            <th scope="col" class="num-col">Batas Min.</th>
            <th scope="col">Status</th>
            <th scope="col" class="actions-col">Aksi</th>
          </tr>
        </thead>
        <tbody>
          {#each filteredItems as item (item.id)}
            <tr class={item.isLow ? "low-row" : undefined}>
              <td>
                <div class="item-name wrap-anywhere">{item.name}</div>
                <div class="item-unit">Satuan: {item.unit}</div>
              </td>
              <td class="num-col">
                <strong>{formatQty(item.qty)}</strong> {item.unit}
              </td>
              <td class="num-col">
                {formatQty(item.minQty)} {item.unit}
              </td>
              <td>
                {#if item.isLow}
                  <span class="badge badge-warning">Stok Menipis</span>
                {:else}
                  <span class="badge badge-success">Aman</span>
                {/if}
              </td>
              <td class="actions-col">
                <div class="row-actions">
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    onclick={() => openMove(item, "in")}
                  >
                    <Icon name="plus" size={14} />
                    Masuk
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    onclick={() => openMove(item, "adjust")}
                  >
                    Koreksi
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary btn-sm"
                    onclick={() => openEditItem(item)}
                  >
                    Ubah
                  </button>
                  <button
                    type="button"
                    class="btn btn-danger-outline btn-sm"
                    aria-label={`Hapus ${item.name}`}
                    onclick={() => (deleteTarget = item)}
                  >
                    <Icon name="trash" size={14} />
                  </button>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  <!-- Riwayat Pergerakan Stok -->
  <section class="movements-section" aria-label="Riwayat pergerakan stok">
    <div class="mov-header">
      <div>
        <h2 class="mov-title">Riwayat Pergerakan Stok</h2>
        <p class="mov-sub">60 pergerakan terbaru (masuk, keluar transaksi, dan koreksi)</p>
      </div>
      <div class="mov-filter">
        <label class="sr-only" for="mov-item-filter">Filter barang</label>
        <select
          id="mov-item-filter"
          class="select"
          bind:value={movementFilterItemId}
          onchange={reloadMovements}
        >
          <option value="">Semua Barang</option>
          {#each items as item (item.id)}
            <option value={item.id}>{item.name}</option>
          {/each}
        </select>
      </div>
    </div>

    {#if movementsError}
      <ErrorBanner message={movementsError} onretry={reloadMovements} />
    {:else if movements.length === 0}
      {@const filteredItem = movementFilterItemId ? itemMap.get(movementFilterItemId) : undefined}
      <EmptyState
        title={filteredItem
          ? `Belum ada pergerakan untuk "${filteredItem.name}"`
          : "Belum ada riwayat pergerakan"}
        description={filteredItem
          ? "Barang ini belum memiliki catatan masuk, keluar, atau koreksi stok."
          : "Pergerakan stok akan tercatat otomatis saat barang masuk, koreksi, atau transaksi kasir."}
      >
        {#snippet action()}
          {#if movementFilterItemId}
            <button
              type="button"
              class="btn btn-secondary btn-sm"
              onclick={() => {
                movementFilterItemId = "";
                reloadMovements();
              }}
            >
              Tampilkan Semua Barang
            </button>
          {/if}
        {/snippet}
      </EmptyState>
    {:else}
      <!-- Scrollable table without focusable children needs tabindex="0" for keyboard scrolling (WCAG 2.1.1) -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="table-wrap" role="region" aria-label="Tabel riwayat pergerakan stok" tabindex="0">
        <table class="table">
          <caption class="sr-only">Riwayat 60 pergerakan stok terbaru</caption>
          <thead>
            <tr>
              <th scope="col">Waktu</th>
              <th scope="col">Barang</th>
              <th scope="col">Jenis</th>
              <th scope="col" class="num-col">Jumlah</th>
              <th scope="col">Catatan</th>
            </tr>
          </thead>
          <tbody>
            {#each movements as mov (mov.id)}
              {@const stk = itemMap.get(mov.stockItemId)}
              <tr>
                <td class="tabular time-cell">{formatDateTime(mov.createdAt)}</td>
                <td class="wrap-anywhere">{stk ? stk.name : mov.stockItemId}</td>
                <td>
                  <span
                    class={[
                      "badge",
                      mov.type === "in"
                        ? "badge-success"
                        : mov.type === "out"
                          ? "badge-neutral"
                          : "badge-warning",
                    ]}
                  >
                    {movementTypeLabel(mov.type)}
                  </span>
                </td>
                <td class="num-col">
                  {#if mov.type === "in"}
                    +{formatQty(mov.qty)}
                  {:else if mov.type === "out"}
                    -{formatQty(mov.qty)}
                  {:else}
                    {mov.qty > 0 ? `+${formatQty(mov.qty)}` : formatQty(mov.qty)}
                  {/if}
                  {#if stk}
                    {stk.unit}
                  {/if}
                </td>
                <td class="wrap-anywhere text-secondary">{mov.note || "-"}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </section>
</div>

<!-- Modal Tambah/Ubah Item Stok -->
<Modal
  open={itemModalOpen}
  title={editingId ? "Ubah Item Stok" : "Tambah Item Stok"}
  onclose={() => {
    if (!itemSaving) itemModalOpen = false;
  }}
  width="460px"
>
  <form
    id="stock-item-form"
    bind:this={itemFormEl}
    class="form-stack"
    onsubmit={handleItemSave}
    novalidate
  >
    <label class="field">
      <span class="field-label">Nama Barang</span>
      <input
        type="text"
        class="input"
        data-field="item-name"
        placeholder="Contoh: Kertas HVS A4 70gr"
        bind:value={itemName}
        aria-invalid={itemInvalidField === "item-name" ? "true" : undefined}
        aria-describedby={itemInvalidField === "item-name" && itemFormError
          ? "stock-item-form-error"
          : undefined}
        oninput={() => {
          if (itemInvalidField === "item-name") itemInvalidField = null;
        }}
        required
      />
    </label>

    <label class="field">
      <span class="field-label">Satuan</span>
      <input
        type="text"
        class="input"
        data-field="item-unit"
        placeholder="Contoh: lembar, botol, pcs, roll"
        bind:value={itemUnit}
        aria-invalid={itemInvalidField === "item-unit" ? "true" : undefined}
        aria-describedby={itemInvalidField === "item-unit" && itemFormError
          ? "stock-item-form-error"
          : undefined}
        oninput={() => {
          if (itemInvalidField === "item-unit") itemInvalidField = null;
        }}
        required
      />
    </label>

    <div class="form-row-2">
      <label class="field">
        <span class="field-label">{editingId ? "Stok Saat Ini" : "Stok Awal"}</span>
        <input
          type="number"
          min="0"
          step="any"
          class="input tabular"
          data-field="item-qty"
          bind:value={itemQty}
          disabled={Boolean(editingId)}
          required={!editingId}
          aria-invalid={itemInvalidField === "item-qty" ? "true" : undefined}
          aria-describedby={itemInvalidField === "item-qty" && itemFormError
            ? "stock-item-form-error"
            : undefined}
          oninput={() => {
            if (itemInvalidField === "item-qty") itemInvalidField = null;
          }}
        />
      </label>

      <label class="field">
        <span class="field-label">Batas Minimum</span>
        <input
          type="number"
          min="0"
          step="any"
          class="input tabular"
          data-field="item-min-qty"
          bind:value={itemMinQty}
          aria-invalid={itemInvalidField === "item-min-qty" ? "true" : undefined}
          aria-describedby={itemInvalidField === "item-min-qty" && itemFormError
            ? "stock-item-form-error"
            : undefined}
          oninput={() => {
            if (itemInvalidField === "item-min-qty") itemInvalidField = null;
          }}
          required
        />
      </label>
    </div>

    {#if editingId}
      <p class="field-hint">
        Perubahan jumlah stok item yang sudah ada hanya dapat dilakukan melalui tombol
        <strong>Masuk</strong> atau <strong>Koreksi</strong>.
      </p>
    {/if}

    {#if itemFormError}
      <div id="stock-item-form-error">
        <ErrorBanner message={itemFormError} />
      </div>
    {/if}
  </form>

  {#snippet footer()}
    <button
      type="button"
      class="btn btn-secondary"
      onclick={() => {
        if (!itemSaving) itemModalOpen = false;
      }}
      aria-disabled={itemSaving ? "true" : undefined}
    >
      Batal
    </button>
    <button
      type="submit"
      form="stock-item-form"
      class="btn btn-primary"
      aria-disabled={itemSaving ? "true" : undefined}
    >
      {itemSaving ? "Menyimpan…" : "Simpan"}
    </button>
  {/snippet}
</Modal>

<!-- Modal Pergerakan Stok -->
<Modal
  open={moveModalOpen}
  title={moveTarget ? `Pergerakan Stok: ${moveTarget.name}` : "Pergerakan Stok"}
  onclose={() => {
    if (!moveSaving) moveModalOpen = false;
  }}
  width="460px"
>
  {#if moveTarget}
    <form
      id="stock-move-form"
      bind:this={moveFormEl}
      class="form-stack"
      onsubmit={handleMoveSubmit}
      novalidate
    >
      <div class="current-stock-box tabular">
        <span>Stok Saat Ini</span>
        <strong>{formatQty(moveTarget.qty)} {moveTarget.unit}</strong>
      </div>

      <div class="field">
        <span id="move-type-label" class="field-label">Jenis Pergerakan</span>
        <div class="move-type-group" role="group" aria-labelledby="move-type-label">
          <button
            type="button"
            class={["type-btn", moveType === "in" && "active"]}
            aria-pressed={moveType === "in"}
            onclick={() => {
              moveType = "in";
              moveQty = 1;
              moveError = null;
              moveInvalidField = null;
            }}
          >
            {#if moveType === "in"}
              <Icon name="check" size={14} />
            {/if}
            <span>Barang Masuk (+)</span>
          </button>
          <button
            type="button"
            class={["type-btn", moveType === "out" && "active"]}
            aria-pressed={moveType === "out"}
            onclick={() => {
              moveType = "out";
              moveQty = 1;
              moveError = null;
              moveInvalidField = null;
            }}
          >
            {#if moveType === "out"}
              <Icon name="check" size={14} />
            {/if}
            <span>Barang Keluar (-)</span>
          </button>
          <button
            type="button"
            class={["type-btn", moveType === "adjust" && "active"]}
            aria-pressed={moveType === "adjust"}
            onclick={() => {
              moveType = "adjust";
              moveQty = moveTarget?.qty ?? 0;
              moveError = null;
              moveInvalidField = null;
            }}
          >
            {#if moveType === "adjust"}
              <Icon name="check" size={14} />
            {/if}
            <span>Koreksi Fisik (=)</span>
          </button>
        </div>
      </div>

      <label class="field">
        <span class="field-label">
          {#if moveType === "in"}
            Jumlah Masuk ({moveTarget.unit})
          {:else if moveType === "out"}
            Jumlah Keluar ({moveTarget.unit})
          {:else}
            Jumlah Stok Fisik Aktual ({moveTarget.unit})
          {/if}
        </span>
        <input
          type="number"
          min={moveType === "adjust" ? "0" : "0.0001"}
          step="any"
          class="input tabular"
          data-field="move-qty"
          bind:value={moveQty}
          aria-invalid={moveInvalidField === "move-qty" ? "true" : undefined}
          aria-describedby={moveInvalidField === "move-qty" && moveError
            ? "stock-move-form-error"
            : undefined}
          oninput={() => {
            if (moveInvalidField === "move-qty") moveInvalidField = null;
          }}
          required
        />
      </label>

      {#if movePreviewQty !== null}
        {@const adjustDelta = Math.round((movePreviewQty - moveTarget.qty) * 10000) / 10000}
        <div class="preview-line tabular">
          Stok setelah simpan:
          <strong class={movePreviewQty < 0 ? "text-danger" : ""}>
            {formatQty(movePreviewQty)} {moveTarget.unit}
          </strong>
          {#if moveType === "adjust"}
            <span>
              (selisih: {adjustDelta > 0 ? `+${formatQty(adjustDelta)}` : formatQty(adjustDelta)}
              {moveTarget.unit})
            </span>
          {/if}
        </div>
      {/if}

      <label class="field">
        <span class="field-label">Catatan (opsional)</span>
        <input
          type="text"
          class="input"
          placeholder={moveType === "in"
            ? "Contoh: Beli 2 dus kertas dari supplier"
            : "Contoh: Hasil hitung ulang rak"}
          bind:value={moveNote}
        />
      </label>

      {#if moveError}
        <div id="stock-move-form-error">
          <ErrorBanner message={moveError} />
        </div>
      {/if}
    </form>
  {/if}

  {#snippet footer()}
    <button
      type="button"
      class="btn btn-secondary"
      onclick={() => {
        if (!moveSaving) moveModalOpen = false;
      }}
      aria-disabled={moveSaving ? "true" : undefined}
    >
      Batal
    </button>
    <button
      type="submit"
      form="stock-move-form"
      class="btn btn-primary"
      aria-disabled={moveSaving ? "true" : undefined}
    >
      {moveSaving ? "Menyimpan…" : "Simpan Pergerakan"}
    </button>
  {/snippet}
</Modal>

<ConfirmDialog
  open={Boolean(deleteTarget)}
  title={deleteTarget ? `Hapus "${deleteTarget.name}"?` : "Hapus barang?"}
  message={deleteTarget
    ? `Barang "${deleteTarget.name}" akan dihapus dari daftar stok aktif dan tidak lagi berkurang otomatis saat transaksi baru. Riwayat pergerakan lama tetap tersimpan.`
    : ""}
  confirmLabel="Hapus Barang"
  danger={true}
  busy={deleteBusy}
  onconfirm={handleDeleteConfirm}
  oncancel={() => {
    if (!deleteBusy) deleteTarget = null;
  }}
/>

<style>
  .low-alert {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-lg);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--text-sm);
  }

  .low-alert-left {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .toolbar {
    padding: var(--space-3) var(--space-4);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .search-box {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1 1 220px;
    min-width: 0;
    max-width: 420px;
    min-height: 36px;
    padding: 0 var(--space-2) 0 var(--space-3);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--text-muted);
    transition:
      border-color 120ms var(--ease-out),
      box-shadow 120ms var(--ease-out);
  }

  .search-box:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .search-box:has(.search-input:focus-visible) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: var(--text-sm);
    line-height: 1.4;
    padding: 6px 0;
  }

  .search-input:focus {
    outline: none;
  }

  .search-clear {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    min-height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    flex-shrink: 0;
    transition:
      background-color 120ms var(--ease-out),
      color 120ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .search-clear:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .checkbox-label {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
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

  .low-row {
    background: var(--warning-soft);
  }

  .item-name {
    font-weight: 600;
  }

  .item-unit {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .actions-col {
    text-align: end;
    white-space: nowrap;
  }

  .row-actions {
    display: inline-flex;
    gap: 6px;
  }

  .movements-section {
    margin-top: var(--space-2);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .mov-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .mov-title {
    font-size: var(--text-lg);
    font-weight: 700;
    line-height: 1.25;
  }

  .mov-sub {
    font-size: var(--text-xs);
    line-height: 1.4;
    color: var(--text-muted);
  }

  .mov-filter {
    min-width: min(220px, 100%);
    max-width: 100%;
  }

  .time-cell {
    white-space: nowrap;
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }

  .text-secondary {
    color: var(--text-secondary);
  }

  .text-danger {
    color: var(--danger);
  }

  .form-stack {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .form-row-2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .current-stock-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    font-size: var(--text-sm);
  }

  .move-type-group {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }

  .type-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-height: 36px;
    padding: 8px 6px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-secondary);
    transition:
      background-color 120ms var(--ease-out),
      border-color 120ms var(--ease-out),
      color 120ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .type-btn:hover:not(.active) {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .type-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }

  :global(.modal-body) .input[aria-invalid="true"] {
    border-color: var(--danger);
  }

  :global(.modal-footer) .btn[aria-disabled="true"] {
    opacity: 0.5;
    cursor: not-allowed;
  }

  :global(.modal-footer) .btn[aria-disabled="true"]:active {
    transform: none;
  }

  .preview-line {
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .field-hint {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    padding: 8px 10px;
    line-height: 1.45;
  }

  @media (max-width: 560px) {
    .form-row-2,
    .move-type-group {
      grid-template-columns: 1fr;
    }

    .mov-filter {
      width: 100%;
    }
  }
</style>
