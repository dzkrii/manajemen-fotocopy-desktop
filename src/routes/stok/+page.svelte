<script lang="ts">
  import { segmentedIndicator } from "$lib/actions/segmentedIndicator";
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
  let itemInitialSnapshot = $state("");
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
  let moveInitialSnapshot = $state("");
  let moveError = $state<string | null>(null);
  let moveInvalidField = $state<string | null>(null);
  let moveFormEl = $state<HTMLFormElement | null>(null);
  let moveSaving = $state(false);

  // Delete confirm
  let deleteTarget = $state<StockItem | null>(null);
  let deleteBusy = $state(false);

  const itemMap = $derived(new Map(items.map((i) => [i.id, i])));
  const lowCount = $derived(items.filter((i) => i.isLow).length);

  const itemDirty = $derived(
    itemModalOpen &&
      JSON.stringify({ name: itemName, unit: itemUnit, qty: itemQty, minQty: itemMinQty }) !==
        itemInitialSnapshot,
  );

  const moveDirty = $derived(
    moveModalOpen &&
      JSON.stringify({ type: moveType, qty: moveQty, note: moveNote }) !== moveInitialSnapshot,
  );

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

  function handleLowFilterKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      onlyLowStock = !onlyLowStock;
      const nextBtn = (e.currentTarget as HTMLElement).parentElement?.querySelector<HTMLButtonElement>(
        `button[aria-checked="true"]`,
      );
      queueMicrotask(() => nextBtn?.focus());
    }
  }

  const MOVE_TYPES: readonly StockMovementType[] = ["in", "out", "adjust"];

  function setMoveType(nextType: StockMovementType) {
    moveType = nextType;
    moveQty = nextType === "adjust" ? (moveTarget?.qty ?? 0) : 1;
    moveError = null;
    moveInvalidField = null;
  }

  function handleMoveTypeKeydown(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const idx = MOVE_TYPES.indexOf(moveType);
    const delta = e.key === "ArrowRight" ? 1 : -1;
    const next = MOVE_TYPES[(idx + delta + MOVE_TYPES.length) % MOVE_TYPES.length];
    setMoveType(next);
    const container = (e.currentTarget as HTMLElement).parentElement;
    queueMicrotask(() => {
      container?.querySelector<HTMLButtonElement>('button[aria-checked="true"]')?.focus();
    });
  }

  function openCreateItem() {
    editingId = undefined;
    itemName = "";
    itemUnit = "lembar";
    itemQty = 0;
    itemMinQty = 50;
    itemFormError = null;
    itemInvalidField = null;
    itemInitialSnapshot = JSON.stringify({
      name: itemName,
      unit: itemUnit,
      qty: itemQty,
      minQty: itemMinQty,
    });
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
    itemInitialSnapshot = JSON.stringify({
      name: itemName,
      unit: itemUnit,
      qty: itemQty,
      minQty: itemMinQty,
    });
    itemModalOpen = true;
  }

  function openMove(item: StockItem, type: StockMovementType) {
    moveTarget = item;
    moveType = type;
    moveQty = type === "adjust" ? item.qty : 1;
    moveNote = "";
    moveError = null;
    moveInvalidField = null;
    moveInitialSnapshot = JSON.stringify({
      type: moveType,
      qty: moveQty,
      note: moveNote,
    });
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
  <title>Stok Bahan &amp; ATK - {storeDisplayName}</title>
</svelte:head>

<div class="stok-page">
  <header class="page-head">
    <div class="page-head-text">
      <h1 class="page-title">Stok bahan &amp; ATK</h1>
      <p class="page-subtitle">Pantau stok kertas, toner, bahan jilid, dan riwayat pergerakan.</p>
    </div>
    <button type="button" class="btn-tactile btn-tactile-primary" onclick={openCreateItem}>
      <Icon name="plus" size={16} />
      <span>Tambah item stok</span>
    </button>
  </header>

  {#if !loading && lowCount > 0}
    <div class="low-notice" role="region" aria-label="Peringatan stok menipis">
      <p class="low-notice-text">
        Ada <span class="tabular">{lowCount}</span> item stok menipis (sama atau di bawah batas minimum).
      </p>
      <button
        type="button"
        class="btn-tactile btn-tactile-secondary btn-tactile-compact"
        aria-pressed={onlyLowStock}
        onclick={() => (onlyLowStock = !onlyLowStock)}
      >
        {onlyLowStock ? "Tampilkan semua" : "Lihat stok menipis"}
      </button>
    </div>
  {/if}

  <div class="toolbar">
    <div class="search-well">
      <Icon name="search" size={16} />
      <label class="sr-only" for="stok-search">Cari item stok</label>
      <input
        bind:this={searchInputEl}
        id="stok-search"
        type="text"
        class="search-input"
        placeholder="Cari barang atau satuan…"
        bind:value={searchQuery}
      />
      {#if searchQuery}
        <button
          type="button"
          class="search-clear touch-target"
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

    <div class="segmented" use:segmentedIndicator role="radiogroup" aria-label="Filter status stok">
      <button
        type="button"
        role="radio"
        aria-checked={!onlyLowStock}
        tabindex={!onlyLowStock ? 0 : -1}
        class={["segmented-option touch-target", !onlyLowStock && "active"]}
        onclick={() => (onlyLowStock = false)}
        onkeydown={handleLowFilterKeydown}
      >
        Semua
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={onlyLowStock}
        tabindex={onlyLowStock ? 0 : -1}
        class={["segmented-option touch-target", onlyLowStock && "active"]}
        onclick={() => (onlyLowStock = true)}
        onkeydown={handleLowFilterKeydown}
      >
        Stok menipis
      </button>
    </div>
  </div>

  {#if error}
    <ErrorBanner
      variant="empty"
      title="Gagal memuat daftar stok."
      message={error}
      onretry={loadAll}
    />
  {:else if loading}
    <div class="loading-panel" role="status" aria-live="polite" aria-busy="true">
      <span class="loading-spinner" aria-hidden="true"></span>
      <span>Memuat daftar stok…</span>
    </div>
  {:else if filteredItems.length === 0}
    {@const q = searchQuery.trim()}
    <EmptyState
      icon={q ? "search" : "stock"}
      title={q && onlyLowStock
        ? `Tidak ada stok menipis untuk "${q}"`
        : q
          ? `Tidak ada hasil untuk "${q}"`
          : onlyLowStock
            ? "Tidak ada stok menipis."
            : "Belum ada item stok."}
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
            class="btn btn-secondary"
            onclick={() => {
              searchQuery = "";
              onlyLowStock = false;
            }}
          >
            Reset filter
          </button>
        {:else}
          <button type="button" class="btn btn-primary" onclick={openCreateItem}>
            Tambah item stok
          </button>
        {/if}
      {/snippet}
    </EmptyState>
  {:else}
    <!-- Scrollable table without forced focusable children keeps keyboard scrolling accessible -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="tactile-table-wrap" role="region" aria-label="Tabel daftar stok barang" tabindex="0">
      <table class="tactile-table">
        <caption class="sr-only">Daftar stok barang dan batas minimum</caption>
        <thead>
          <tr>
            <th scope="col">Nama barang</th>
            <th scope="col">Stok saat ini</th>
            <th scope="col">Batas min.</th>
            <th scope="col">Status</th>
            <th scope="col" class="actions-col">Aksi</th>
          </tr>
        </thead>
        <tbody>
          {#each filteredItems as item (item.id)}
            <tr>
              <td class="primary-cell">
                <span class="cell-truncate" title={item.name}>{item.name}</span>
              </td>
              <td class="tabular">{formatQty(item.qty)} {item.unit}</td>
              <td class="tabular">{formatQty(item.minQty)} {item.unit}</td>
              <td>
                <span class={["status-cell", item.isLow ? "status-warning" : "status-success"]}>
                  <span class="status-dot" aria-hidden="true"></span>
                  <span>{item.isLow ? "Stok menipis" : "Aman"}</span>
                </span>
              </td>
              <td class="actions-col">
                <div class="row-actions">
                  <button
                    type="button"
                    class="row-pill row-pill-icon touch-target"
                    onclick={() => openMove(item, "in")}
                  >
                    <Icon name="plus" size={14} />
                    <span>Masuk</span>
                  </button>
                  <button
                    type="button"
                    class="row-pill touch-target"
                    onclick={() => openMove(item, "adjust")}
                  >
                    Koreksi
                  </button>
                  <button
                    type="button"
                    class="row-pill touch-target"
                    onclick={() => openEditItem(item)}
                  >
                    Ubah
                  </button>
                  <button
                    type="button"
                    class="row-icon-danger touch-target"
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
      <div class="mov-head-text">
        <h2 class="mov-title">Riwayat pergerakan stok</h2>
        <p class="mov-sub">60 pergerakan terbaru (masuk, keluar transaksi, dan koreksi).</p>
      </div>
      <div class="mov-filter">
        <label class="sr-only" for="mov-item-filter">Filter barang</label>
        <span class="select-wrap">
          <select
            id="mov-item-filter"
            class="tactile-select-trigger"
            bind:value={movementFilterItemId}
            onchange={reloadMovements}
          >
            <option value="">Semua barang</option>
            {#each items as item (item.id)}
              <option value={item.id}>{item.name}</option>
            {/each}
          </select>
          <span class="select-chevron" aria-hidden="true">
            <Icon name="chevron-down" size={16} />
          </span>
        </span>
      </div>
    </div>

    {#if movementsError}
      <ErrorBanner
        variant="empty"
        title="Gagal memuat riwayat pergerakan."
        message={movementsError}
        onretry={reloadMovements}
      />
    {:else if movements.length === 0}
      {@const filteredItem = movementFilterItemId ? itemMap.get(movementFilterItemId) : undefined}
      <EmptyState
        icon="history"
        title={filteredItem
          ? `Belum ada pergerakan untuk "${filteredItem.name}"`
          : "Belum ada riwayat pergerakan."}
        description={filteredItem
          ? "Barang ini belum memiliki catatan masuk, keluar, atau koreksi stok."
          : "Pergerakan stok tercatat otomatis saat barang masuk, koreksi, atau transaksi kasir."}
      >
        {#snippet action()}
          {#if movementFilterItemId}
            <button
              type="button"
              class="btn btn-secondary"
              onclick={() => {
                movementFilterItemId = "";
                reloadMovements();
              }}
            >
              Tampilkan semua barang
            </button>
          {/if}
        {/snippet}
      </EmptyState>
    {:else}
      <!-- Scrollable table without focusable children needs tabindex="0" for keyboard scrolling (WCAG 2.1.1) -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="tactile-table-wrap" role="region" aria-label="Tabel riwayat pergerakan stok" tabindex="0">
        <table class="tactile-table">
          <caption class="sr-only">Riwayat 60 pergerakan stok terbaru</caption>
          <thead>
            <tr>
              <th scope="col">Waktu</th>
              <th scope="col">Barang</th>
              <th scope="col">Jenis</th>
              <th scope="col">Jumlah</th>
              <th scope="col">Catatan</th>
            </tr>
          </thead>
          <tbody>
            {#each movements as mov (mov.id)}
              {@const stk = itemMap.get(mov.stockItemId)}
              {@const itemLabel = stk ? stk.name : mov.stockItemId}
              <tr>
                <td class="primary-cell tabular">{formatDateTime(mov.createdAt)}</td>
                <td>
                  <span class="cell-truncate" title={itemLabel}>{itemLabel}</span>
                </td>
                <td>
                  <span
                    class={[
                      "status-cell",
                      mov.type === "in"
                        ? "status-success"
                        : mov.type === "out"
                          ? "status-neutral"
                          : "status-warning",
                    ]}
                  >
                    <span class="status-dot" aria-hidden="true"></span>
                    <span>{movementTypeLabel(mov.type)}</span>
                  </span>
                </td>
                <td class="tabular">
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
                <td>
                  {#if mov.note}
                    <span class="cell-truncate" title={mov.note}>{mov.note}</span>
                  {:else}
                    <span class="empty-dash">–</span>
                  {/if}
                </td>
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
  title={editingId ? "Ubah item stok" : "Tambah item stok"}
  width="620px"
  closeOnBackdrop={!itemSaving && !itemDirty}
  onclose={() => {
    if (!itemSaving) itemModalOpen = false;
  }}
>
  <form
    id="stock-item-form"
    bind:this={itemFormEl}
    class="form-stack"
    onsubmit={handleItemSave}
    novalidate
  >
    <label class="well-field">
      <span class="well-label">Nama barang</span>
      <input
        type="text"
        class="well-input"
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

    <label class="well-field">
      <span class="well-label">Satuan</span>
      <input
        type="text"
        class="well-input"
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
      <label class="well-field">
        <span class="well-label">{editingId ? "Stok saat ini" : "Stok awal"}</span>
        <input
          type="number"
          min="0"
          step="any"
          class="well-input tabular"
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

      <label class="well-field">
        <span class="well-label">Batas minimum</span>
        <input
          type="number"
          min="0"
          step="any"
          class="well-input tabular"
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
        Perubahan jumlah stok item yang sudah ada dilakukan melalui tombol Masuk atau Koreksi.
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
      <span class="btn-label-slot">
        {#if itemSaving}
          <span class="btn-label-state">
            <span class="btn-spinner" aria-hidden="true"></span>
            <span>Menyimpan…</span>
          </span>
        {:else}
          <span class="btn-label-state">Simpan</span>
        {/if}
      </span>
    </button>
  {/snippet}
</Modal>

<!-- Modal Pergerakan Stok -->
<Modal
  open={moveModalOpen}
  title={moveTarget ? `Pergerakan stok: ${moveTarget.name}` : "Pergerakan stok"}
  width="620px"
  closeOnBackdrop={!moveSaving && !moveDirty}
  onclose={() => {
    if (!moveSaving) moveModalOpen = false;
  }}
>
  {#if moveTarget}
    <form
      id="stock-move-form"
      bind:this={moveFormEl}
      class="form-stack"
      onsubmit={handleMoveSubmit}
      novalidate
    >
      <div class="current-stock-row tabular">
        <span class="current-stock-label">Stok saat ini</span>
        <span class="current-stock-val">{formatQty(moveTarget.qty)} {moveTarget.unit}</span>
      </div>

      <div class="well-field">
        <span id="move-type-label" class="well-label">Jenis pergerakan</span>
        <div class="segmented segmented-modal" use:segmentedIndicator role="radiogroup" aria-labelledby="move-type-label">
          <button
            type="button"
            role="radio"
            aria-checked={moveType === "in"}
            tabindex={moveType === "in" ? 0 : -1}
            class={["segmented-option touch-target", moveType === "in" && "active"]}
            onclick={() => setMoveType("in")}
            onkeydown={handleMoveTypeKeydown}
          >
            Barang masuk (+)
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={moveType === "out"}
            tabindex={moveType === "out" ? 0 : -1}
            class={["segmented-option touch-target", moveType === "out" && "active"]}
            onclick={() => setMoveType("out")}
            onkeydown={handleMoveTypeKeydown}
          >
            Barang keluar (-)
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={moveType === "adjust"}
            tabindex={moveType === "adjust" ? 0 : -1}
            class={["segmented-option touch-target", moveType === "adjust" && "active"]}
            onclick={() => setMoveType("adjust")}
            onkeydown={handleMoveTypeKeydown}
          >
            Koreksi fisik (=)
          </button>
        </div>
      </div>

      <label class="well-field">
        <span class="well-label">
          {#if moveType === "in"}
            Jumlah masuk ({moveTarget.unit})
          {:else if moveType === "out"}
            Jumlah keluar ({moveTarget.unit})
          {:else}
            Jumlah stok fisik aktual ({moveTarget.unit})
          {/if}
        </span>
        <input
          type="number"
          min={moveType === "adjust" ? "0" : "0.0001"}
          step="any"
          class="well-input tabular"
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
          <span class={["preview-val", movePreviewQty < 0 && "text-danger"]}>
            {formatQty(movePreviewQty)} {moveTarget.unit}
          </span>
          {#if moveType === "adjust"}
            <span class="preview-delta">
              (selisih: {adjustDelta > 0 ? `+${formatQty(adjustDelta)}` : formatQty(adjustDelta)}
              {moveTarget.unit})
            </span>
          {/if}
        </div>
      {/if}

      <label class="well-field">
        <span class="well-label">
          Catatan <span class="meta-optional">(opsional)</span>
        </span>
        <input
          type="text"
          class="well-input"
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
      <span class="btn-label-slot">
        {#if moveSaving}
          <span class="btn-label-state">
            <span class="btn-spinner" aria-hidden="true"></span>
            <span>Menyimpan…</span>
          </span>
        {:else}
          <span class="btn-label-state">Simpan pergerakan</span>
        {/if}
      </span>
    </button>
  {/snippet}
</Modal>

<ConfirmDialog
  open={Boolean(deleteTarget)}
  title={deleteTarget ? `Hapus "${deleteTarget.name}"?` : "Hapus barang?"}
  message={deleteTarget
    ? `Barang "${deleteTarget.name}" akan dihapus dari daftar stok aktif dan tidak lagi berkurang otomatis saat transaksi baru. Riwayat pergerakan lama tetap tersimpan.`
    : ""}
  confirmLabel="Hapus barang"
  danger={true}
  busy={deleteBusy}
  onconfirm={handleDeleteConfirm}
  oncancel={() => {
    if (!deleteBusy) deleteTarget = null;
  }}
/>

<style>
  .stok-page {
    --stok-focus-ring: var(--text-muted);
    --stok-well-bg: var(--bg-hover);
    --stok-well-focus: var(--bg-active);
    --stok-modal-well-bg: var(--bg-hover);
    --stok-modal-well-focus: var(--bg-active);
    --stok-btn-bg: var(--bg-surface);
    --stok-btn-hover: var(--bg-hover);
    --stok-btn-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --stok-primary-shadow: 0 0 0 1px var(--bg-app);
    --stok-table-shadow: 0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent);
    --stok-notice-bg: var(--warning-soft);

    width: 100%;
    max-width: 1200px;
    margin: 0 auto;
    padding: var(--space-6) var(--space-5) var(--space-8);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  :global(:root[data-theme="gelap"]) .stok-page,
  :global(:root[data-theme="malam"]) .stok-page {
    --stok-well-bg: var(--bg-subtle);
    --stok-well-focus: var(--bg-hover);
    --stok-modal-well-bg: var(--bg-subtle);
    --stok-modal-well-focus: var(--bg-hover);
    --stok-btn-bg: var(--bg-hover);
    --stok-btn-hover: var(--bg-active);
    --stok-btn-shadow:
      0 0 0 0.5px var(--border-strong),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --stok-primary-shadow:
      0 0 0 0.5px var(--accent-solid),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --stok-table-shadow: 0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --stok-notice-bg: color-mix(in srgb, var(--warning) 14%, var(--bg-surface));
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .stok-page {
      --stok-well-bg: var(--bg-subtle);
      --stok-well-focus: var(--bg-hover);
      --stok-modal-well-bg: var(--bg-subtle);
      --stok-modal-well-focus: var(--bg-hover);
      --stok-btn-bg: var(--bg-hover);
      --stok-btn-hover: var(--bg-active);
      --stok-btn-shadow:
        0 0 0 0.5px var(--border-strong),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --stok-primary-shadow:
        0 0 0 0.5px var(--accent-solid),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --stok-table-shadow: 0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --stok-notice-bg: color-mix(in srgb, var(--warning) 14%, var(--bg-surface));
    }
  }

  .page-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }

  .page-head-text {
    min-width: 0;
  }

  .page-title {
    font-size: 20px;
    font-weight: 500;
    line-height: 28px;
    letter-spacing: -0.01em;
    color: var(--text-primary);
  }

  .page-subtitle {
    margin-top: 6px;
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-secondary);
  }

  .btn-tactile {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 36px;
    padding: 8px 12px 8px 10px;
    border: none;
    border-radius: var(--radius-sm);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    letter-spacing: -0.01em;
    white-space: nowrap;
    user-select: none;
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out);
  }

  .btn-tactile:active:not(:disabled) {
    transform: scale(0.97);
  }

  .btn-tactile:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  .btn-tactile-primary {
    background: var(--accent-solid);
    color: var(--accent-contrast);
    box-shadow: var(--stok-primary-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .btn-tactile-primary:hover:not(:disabled) {
      background: var(--accent-solid-hover);
    }
  }

  .btn-tactile-secondary {
    padding: 8px 12px;
    background: var(--stok-btn-bg);
    color: var(--text-primary);
    box-shadow: var(--stok-btn-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .btn-tactile-secondary:hover:not(:disabled) {
      background: var(--stok-btn-hover);
    }
  }

  .btn-tactile-compact {
    min-height: 32px;
    padding: 6px 12px;
  }

  .low-notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: 12px 16px;
    border-radius: var(--radius-lg);
    background: var(--stok-notice-bg);
    box-shadow: 0 0 0 0.5px var(--warning-border);
    color: var(--warning);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  .low-notice-text {
    margin: 0;
    flex: 1 1 220px;
    min-width: 0;
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .search-well {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1 1 240px;
    min-width: 0;
    max-width: 400px;
    min-height: 36px;
    padding: 0 var(--space-2) 0 var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: var(--stok-well-bg);
    color: var(--text-muted);
    transition: background-color 150ms var(--ease-out);
  }

  .search-well:focus-within {
    background: var(--stok-well-focus);
  }

  .search-well:has(.search-input:focus-visible) {
    box-shadow: 0 0 0 2px var(--stok-focus-ring);
  }

  .search-input {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    padding: 8px 0;
  }

  .search-input::placeholder {
    color: var(--text-muted);
  }

  .search-input:focus {
    outline: none;
  }

  .search-clear {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: none;
    border-radius: var(--radius-full);
    background: transparent;
    color: var(--text-muted);
    flex-shrink: 0;
    transition:
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .search-clear:active {
    transform: scale(0.92);
  }

  .search-clear:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .search-clear:hover {
      background: var(--bg-surface);
      color: var(--text-primary);
    }
  }

  .segmented {
    --seg-indicator-bg: var(--stok-btn-bg);
    --seg-indicator-shadow: var(--stok-btn-shadow);
    display: inline-grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    align-items: center;
    gap: 4px;
    min-height: 36px;
    padding: 4px;
    border-radius: var(--radius-full);
    background: var(--stok-well-bg);
    flex-shrink: 0;
  }

  .segmented-modal {
    width: fit-content;
    max-width: 100%;
    background: var(--modal-well-bg, var(--bg-hover));
  }

  .segmented-modal .segmented-option:focus-visible {
    outline: 2px solid var(--modal-focus-ring, var(--text-muted));
    outline-offset: 2px;
  }

  .segmented-modal {
    --seg-indicator-bg: var(--modal-btn-bg, var(--bg-surface));
    --seg-indicator-shadow: var(--modal-btn-shadow);
  }

  .segmented-modal .segmented-option.active {
    color: var(--text-primary);
  }

  .segmented-option {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 28px;
    padding: 4px 11px;
    border: none;
    border-radius: var(--radius-full);
    background: transparent;
    color: var(--text-secondary);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    letter-spacing: -0.01em;
    white-space: nowrap;
    transition:
      color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .segmented-option:active {
    transform: scale(0.97);
  }

  .segmented-option:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .segmented-option:hover:not(.active) {
      color: var(--text-primary);
    }
  }

  .segmented-option.active {
    color: var(--text-primary);
  }

  .loading-panel {
    padding: 44px var(--space-5);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    color: var(--text-muted);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  :global(:root[data-theme="gelap"]) .loading-panel,
  :global(:root[data-theme="malam"]) .loading-panel {
    box-shadow: 0 0 0 0.5px var(--border);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .loading-panel {
      box-shadow: 0 0 0 0.5px var(--border);
    }
  }

  .loading-spinner {
    width: 18px;
    height: 18px;
    border-radius: var(--radius-full);
    border: 1.5px solid var(--text-muted);
    border-top-color: transparent;
    animation: stok-spin 650ms linear infinite;
  }

  @keyframes stok-spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .loading-spinner {
      animation: none;
      opacity: 0.7;
    }
  }

  .tactile-table-wrap {
    width: 100%;
    overflow-x: auto;
    border: 0.5px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--stok-table-shadow);
  }

  .tactile-table-wrap:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  .tactile-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  .tactile-table th,
  .tactile-table td {
    height: 38px;
    padding: 9px 14px;
    text-align: left;
    vertical-align: middle;
    border-bottom: 0.5px solid var(--border);
    white-space: nowrap;
  }

  .tactile-table td.actions-col {
    padding: 6px 14px;
  }

  .tactile-table th + th,
  .tactile-table td + td {
    border-left: 0.5px solid var(--border);
  }

  .tactile-table th {
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  .tactile-table td {
    color: var(--text-secondary);
  }

  .tactile-table td.primary-cell {
    color: var(--text-primary);
  }

  .tactile-table tbody tr {
    transition: background-color 150ms var(--ease-out);
  }

  .tactile-table tbody tr:last-child td {
    border-bottom: none;
  }

  @media (hover: hover) and (pointer: fine) {
    .tactile-table tbody tr:hover {
      background: var(--bg-subtle);
    }
  }

  .cell-truncate {
    display: inline-block;
    max-width: 32ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: bottom;
  }

  .tabular {
    font-variant-numeric: tabular-nums;
  }

  .empty-dash {
    color: var(--text-muted);
  }

  .status-cell {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background: currentColor;
    flex-shrink: 0;
  }

  .status-success {
    color: var(--success);
  }

  .status-warning {
    color: var(--warning);
  }

  .status-neutral {
    color: var(--text-muted);
  }

  .actions-col {
    width: 1%;
    white-space: nowrap;
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .row-pill {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    height: 24px;
    padding: 0 10px;
    border: none;
    border-radius: var(--radius-full);
    background: var(--stok-btn-bg);
    color: var(--text-primary);
    box-shadow: var(--stok-btn-shadow);
    font-size: 12px;
    font-weight: 500;
    line-height: 20px;
    letter-spacing: -0.01em;
    white-space: nowrap;
    user-select: none;
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out);
  }

  .row-pill-icon {
    padding: 0 10px 0 8px;
  }

  .row-pill:active {
    transform: scale(0.97);
  }

  .row-pill:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .row-pill:hover {
      background: var(--stok-btn-hover);
    }
  }

  .row-icon-danger {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: none;
    border-radius: var(--radius-full);
    background: transparent;
    color: var(--danger);
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out);
  }

  .row-icon-danger:active {
    transform: scale(0.92);
  }

  .row-icon-danger:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .row-icon-danger:hover {
      background: var(--danger-soft);
    }

    :global(:root[data-theme="gelap"]) .row-icon-danger:hover,
    :global(:root[data-theme="malam"]) .row-icon-danger:hover {
      background: color-mix(in srgb, var(--danger) 18%, var(--bg-surface));
    }
  }

  /* Movements Section */
  .movements-section {
    margin-top: var(--space-4);
    padding-top: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
  }

  .mov-header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }

  .mov-head-text {
    min-width: 0;
  }

  .mov-title {
    font-size: 20px;
    font-weight: 500;
    line-height: 28px;
    letter-spacing: -0.01em;
    color: var(--text-primary);
  }

  .mov-sub {
    margin-top: 6px;
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-secondary);
  }

  .mov-filter {
    min-width: min(220px, 100%);
    max-width: 100%;
  }

  .select-wrap {
    position: relative;
    display: block;
    width: 100%;
  }

  .tactile-select-trigger {
    width: 100%;
    min-width: 0;
    min-height: 36px;
    padding: 8px 32px 8px 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--stok-btn-bg);
    color: var(--text-primary);
    box-shadow: var(--stok-btn-shadow);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    appearance: none;
    cursor: pointer;
    transition: background-color 150ms var(--ease-out);
  }

  .tactile-select-trigger:focus-visible {
    outline: 2px solid var(--stok-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .tactile-select-trigger:hover {
      background: var(--stok-btn-hover);
    }
  }

  .select-chevron {
    position: absolute;
    right: 10px;
    top: 50%;
    transform: translateY(-50%);
    pointer-events: none;
    display: inline-flex;
    color: var(--text-muted);
  }

  /* Modal form styles */
  .form-stack {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .form-row-2 {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .well-field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .well-label {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-primary);
  }

  .meta-optional {
    color: var(--text-muted);
  }

  .well-input {
    width: 100%;
    min-width: 0;
    min-height: 36px;
    padding: 8px 12px;
    border: none;
    border-radius: var(--radius-sm);
    background: var(--modal-well-bg, var(--bg-hover));
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    transition: background-color 150ms var(--ease-out);
  }

  .well-input::placeholder {
    color: var(--text-muted);
  }

  .well-input:focus {
    background: var(--modal-well-focus, var(--bg-active));
    outline: none;
    box-shadow: 0 0 0 2px var(--modal-focus-ring, var(--text-muted));
  }

  .well-input:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .well-input[aria-invalid="true"] {
    box-shadow: 0 0 0 1px var(--danger);
  }

  .well-input[aria-invalid="true"]:focus {
    box-shadow: 0 0 0 2px var(--danger);
  }

  .current-stock-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--bg-subtle);
    box-shadow: 0 0 0 0.5px var(--border);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  .current-stock-label {
    color: var(--text-secondary);
  }

  .current-stock-val {
    color: var(--text-primary);
  }

  .preview-line {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-secondary);
  }

  .preview-val {
    color: var(--text-primary);
  }

  .preview-val.text-danger {
    color: var(--danger);
  }

  .preview-delta {
    color: var(--text-muted);
  }

  .field-hint {
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
    color: var(--text-secondary);
    background: var(--bg-subtle);
    box-shadow: 0 0 0 0.5px var(--border);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
  }

  .btn-label-slot {
    display: inline-grid;
    place-items: center;
  }

  .btn-label-state {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
  }

  .btn-spinner {
    width: 14px;
    height: 14px;
    border-radius: var(--radius-full);
    border: 1.5px solid currentColor;
    border-top-color: transparent;
    animation: stok-spin 650ms linear infinite;
  }

  @media (prefers-reduced-motion: reduce) {
    .btn-spinner {
      animation: none;
      opacity: 0.75;
    }
  }

  @media (pointer: coarse) {
    .search-input,
    .well-input,
    .tactile-select-trigger {
      font-size: 16px;
    }

    .touch-target::after {
      content: "";
      position: absolute;
      left: 50%;
      top: 50%;
      width: max(100%, 44px);
      height: max(100%, 44px);
      transform: translate(-50%, -50%);
    }

    .row-actions {
      gap: 20px;
    }
  }

  @media screen and (max-width: 47.99rem) {
    .stok-page {
      padding: var(--space-5);
    }

    .page-head,
    .mov-header {
      flex-direction: column;
      align-items: stretch;
      gap: var(--space-3);
    }

    .page-subtitle,
    .mov-sub {
      font-size: 14px;
      line-height: 20px;
    }

    .btn-tactile,
    .btn-tactile-compact {
      width: 100%;
      min-height: 44px;
      font-size: 15px;
      line-height: 24px;
    }

    .low-notice {
      font-size: 14px;
      line-height: 20px;
    }

    .toolbar {
      flex-direction: column;
      align-items: stretch;
    }

    .search-well {
      max-width: none;
      flex: 0 0 auto;
      min-height: 44px;
      background: var(--bg-surface);
      box-shadow: var(--stok-btn-shadow);
    }

    :global(:root[data-theme="gelap"]) .search-well,
    :global(:root[data-theme="malam"]) .search-well {
      background: var(--stok-well-bg);
      box-shadow: none;
    }

    @media (prefers-color-scheme: dark) {
      :global(:root:not([data-theme])) .search-well {
        background: var(--stok-well-bg);
        box-shadow: none;
      }
    }

    .search-input {
      font-size: 16px;
      line-height: 24px;
    }

    .segmented {
      width: 100%;
      min-height: 42px;
    }

    .segmented-modal {
      grid-auto-flow: row;
      border-radius: var(--radius-md);
    }

    .segmented-option {
      flex: 1 1 auto;
      min-height: 34px;
      font-size: 14px;
    }

    .mov-filter {
      width: 100%;
    }

    .tactile-select-trigger {
      min-height: 44px;
      font-size: 15px;
      line-height: 24px;
    }

    .tactile-table-wrap {
      scrollbar-width: none;
    }

    .tactile-table-wrap::-webkit-scrollbar {
      display: none;
    }

    .tactile-table th,
    .tactile-table td {
      height: 44px;
      font-size: 15px;
      line-height: 24px;
    }

    .form-row-2 {
      grid-template-columns: 1fr;
    }

    .well-label,
    .current-stock-row {
      font-size: 15px;
      line-height: 24px;
    }

    .well-input {
      min-height: 44px;
      font-size: 16px;
      line-height: 24px;
    }

    .preview-line,
    .field-hint {
      font-size: 14px;
      line-height: 20px;
    }
  }
</style>
