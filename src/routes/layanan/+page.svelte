<script lang="ts">
  import { segmentedIndicator } from "$lib/actions/segmentedIndicator";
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
  import { settingsStore } from "$lib/stores/settings.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";
  import Pager from "$lib/components/Pager.svelte";

  const PAGE_SIZE = 20;

  const CATEGORY_DOT_COLOR: Record<ServiceCategory, string> = {
    fotocopy: "var(--cat-fotocopy-fg)",
    print: "var(--cat-print-fg)",
    scan: "var(--cat-scan-fg)",
    jilid: "var(--cat-jilid-fg)",
    laminating: "var(--cat-laminating-fg)",
    atk: "var(--cat-atk-fg)",
    lainnya: "var(--text-muted)",
  };

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  let services = $state<Service[]>([]);
  let stockItems = $state<StockItem[]>([]);
  let includeInactive = $state(true);
  let selectedCategory = $state<"semua" | ServiceCategory>("semua");
  let searchQuery = $state("");
  let searchInputEl = $state<HTMLInputElement | null>(null);
  let page = $state(1);

  let tableWrapEl = $state<HTMLDivElement | null>(null);
  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);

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
  let formInitialSnapshot = $state("");
  let formError = $state<string | null>(null);
  let invalidField = $state<string | null>(null);
  let formEl = $state<HTMLFormElement | null>(null);
  let saving = $state(false);

  // Delete dialog state
  let deleteTarget = $state<Service | null>(null);
  let deleteBusy = $state(false);

  const stockMap = $derived(new Map(stockItems.map((s) => [s.id, s])));

  const formSnapshot = $derived(
    JSON.stringify({
      name: formName,
      category: formCategory,
      unit: formUnit,
      price: formPrice,
      active: formActive,
      tiers: formTiers,
      usage: formUsage,
    }),
  );

  const isFormDirty = $derived(formOpen && formSnapshot !== formInitialSnapshot);

  const categoryCounts = $derived.by(() => {
    const counts = new Map<ServiceCategory, number>();
    for (const s of services) {
      counts.set(s.category, (counts.get(s.category) ?? 0) + 1);
    }
    return counts;
  });

  const visibleCategories = $derived(
    SERVICE_CATEGORIES.filter((cat) => (categoryCounts.get(cat.value) ?? 0) > 0),
  );

  const isFiltered = $derived(
    searchQuery.trim().length > 0 || selectedCategory !== "semua",
  );

  const filteredServices = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return services.filter((s) => {
      if (selectedCategory !== "semua" && s.category !== selectedCategory) {
        return false;
      }
      if (!q) return true;
      return (
        s.name.toLowerCase().includes(q) ||
        categoryLabel(s.category).toLowerCase().includes(q) ||
        s.unit.toLowerCase().includes(q)
      );
    });
  });

  const pagedServices = $derived(
    filteredServices.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE),
  );

  $effect(() => {
    if (
      selectedCategory !== "semua" &&
      !loading &&
      (categoryCounts.get(selectedCategory) ?? 0) === 0
    ) {
      selectedCategory = "semua";
      page = 1;
    }
  });

  function updateTableScrollState() {
    if (!tableWrapEl) {
      canScrollLeft = false;
      canScrollRight = false;
      return;
    }
    const { scrollLeft, scrollWidth, clientWidth } = tableWrapEl;
    canScrollLeft = scrollLeft > 2;
    canScrollRight = scrollLeft + clientWidth < scrollWidth - 2;
  }

  $effect(() => {
    pagedServices;
    const el = tableWrapEl;
    if (!el) {
      canScrollLeft = false;
      canScrollRight = false;
      return;
    }
    queueMicrotask(updateTableScrollState);
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(() => updateTableScrollState());
    ro.observe(el);
    const tableEl = el.querySelector("table");
    if (tableEl) ro.observe(tableEl);
    return () => ro.disconnect();
  });

  function formatTiersTitle(tiers: Service["tiers"]): string {
    return tiers.map((t) => `≥${t.minQty}: ${formatRupiah(t.price)}`).join(", ");
  }

  function formatUsageItem(usage: Service["stockUsage"][number]): string {
    const stk = stockMap.get(usage.stockItemId);
    return `${stk ? stk.name : "Stok"} × ${formatQty(usage.qtyPerUnit)}`;
  }

  function formatUsageTitle(usages: Service["stockUsage"]): string {
    return usages.map((u) => formatUsageItem(u)).join(", ");
  }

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

  function setStatusFilter(nextIncludeInactive: boolean) {
    if (includeInactive === nextIncludeInactive) return;
    includeInactive = nextIncludeInactive;
    page = 1;
    loadData();
  }

  function setCategoryFilter(category: "semua" | ServiceCategory) {
    if (selectedCategory === category) return;
    selectedCategory = category;
    page = 1;
  }

  function resetFilters() {
    searchQuery = "";
    selectedCategory = "semua";
    page = 1;
  }

  function handleToggleKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      setStatusFilter(!includeInactive);
      const nextBtn = (e.currentTarget as HTMLElement).parentElement?.querySelector<HTMLButtonElement>(
        `button[aria-checked="${String(includeInactive === true ? "true" : "false")}"]`,
      );
      nextBtn?.focus();
    }
  }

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
    invalidField = null;
    formInitialSnapshot = JSON.stringify({
      name: formName,
      category: formCategory,
      unit: formUnit,
      price: formPrice,
      active: formActive,
      tiers: formTiers,
      usage: formUsage,
    });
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
    invalidField = null;
    formInitialSnapshot = JSON.stringify({
      name: formName,
      category: formCategory,
      unit: formUnit,
      price: formPrice,
      active: formActive,
      tiers: formTiers,
      usage: formUsage,
    });
    formOpen = true;
  }

  function focusInvalidField(fieldKey: string) {
    invalidField = fieldKey;
    queueMicrotask(() => {
      formEl?.querySelector<HTMLElement>(`[data-field="${fieldKey}"]`)?.focus();
    });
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
    if (saving) return;
    formError = null;
    invalidField = null;

    if (!formName.trim()) {
      formError = "Isi nama layanan terlebih dahulu.";
      focusInvalidField("name");
      return;
    }
    if (!Number.isFinite(formPrice) || formPrice < 0) {
      formError = "Isi harga dasar 0 atau lebih.";
      focusInvalidField("price");
      return;
    }

    const seenTierQty = new Set<number>();
    for (let i = 0; i < formTiers.length; i++) {
      const tier = formTiers[i];
      if (!Number.isFinite(tier.minQty) || tier.minQty < 2) {
        formError = "Minimal qty tier grosir adalah 2.";
        focusInvalidField(`tier-min-${i}`);
        return;
      }
      if (!Number.isFinite(tier.price) || tier.price < 0) {
        formError = "Harga tier tidak boleh negatif.";
        focusInvalidField(`tier-price-${i}`);
        return;
      }
      if (seenTierQty.has(Math.round(tier.minQty))) {
        formError = `Minimal qty ${tier.minQty} sudah digunakan. Pilih angka lain.`;
        focusInvalidField(`tier-min-${i}`);
        return;
      }
      seenTierQty.add(Math.round(tier.minQty));
    }

    for (let i = 0; i < formUsage.length; i++) {
      const usage = formUsage[i];
      if (!usage.stockItemId) {
        formError = "Pilih barang stok pada pemakaian stok.";
        focusInvalidField(`usage-stock-${i}`);
        return;
      }
      if (!Number.isFinite(usage.qtyPerUnit) || usage.qtyPerUnit <= 0) {
        formError = "Isi qty pemakaian stok per unit lebih dari 0.";
        focusInvalidField(`usage-qty-${i}`);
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

<svelte:head>
  <title>Layanan &amp; Harga - {storeDisplayName}</title>
</svelte:head>

<div class="layanan-page">
  <header class="page-head">
    <div class="page-head-text">
      <h1 class="page-title">Layanan &amp; harga</h1>
      <p class="page-subtitle">Atur tarif dasar, tier harga grosir, dan pemakaian stok otomatis.</p>
    </div>
    <button type="button" class="btn-tactile btn-tactile-primary" onclick={openCreate}>
      <Icon name="plus" size={16} />
      <span>Tambah layanan</span>
    </button>
  </header>

  <div class="toolbar">
    <div class="toolbar-search-group">
      <div class="search-well">
        <Icon name="search" size={16} />
        <label class="sr-only" for="layanan-search">Cari layanan</label>
        <input
          bind:this={searchInputEl}
          id="layanan-search"
          type="text"
          class="search-input"
          placeholder="Cari layanan atau kategori…"
          value={searchQuery}
          oninput={(e) => {
            searchQuery = e.currentTarget.value;
            page = 1;
          }}
        />
        {#if searchQuery}
          <button
            type="button"
            class="search-clear touch-target"
            aria-label="Hapus pencarian"
            onclick={() => {
              searchQuery = "";
              page = 1;
              searchInputEl?.focus();
            }}
          >
            <Icon name="close" size={14} />
          </button>
        {/if}
      </div>

      {#if !loading && !error && services.length > 0}
        <span class="result-count tabular" aria-live="polite">
          {#if isFiltered}
            {filteredServices.length} dari {services.length} layanan
          {:else}
            {services.length} layanan
          {/if}
        </span>
      {/if}
    </div>

    <div class="segmented" use:segmentedIndicator role="radiogroup" aria-label="Filter status layanan">
      <button
        type="button"
        role="radio"
        aria-checked={includeInactive}
        tabindex={includeInactive ? 0 : -1}
        class={["segmented-option touch-target", includeInactive && "active"]}
        onclick={() => setStatusFilter(true)}
        onkeydown={handleToggleKeydown}
      >
        Semua
      </button>
      <button
        type="button"
        role="radio"
        aria-checked={!includeInactive}
        tabindex={!includeInactive ? 0 : -1}
        class={["segmented-option touch-target", !includeInactive && "active"]}
        onclick={() => setStatusFilter(false)}
        onkeydown={handleToggleKeydown}
      >
        Aktif
      </button>
    </div>
  </div>

  {#if !loading && !error && services.length > 0}
    <div class="category-tabs" role="group" aria-label="Filter kategori layanan">
      <button
        type="button"
        aria-pressed={selectedCategory === "semua"}
        class={["cat-tab touch-target", selectedCategory === "semua" && "active"]}
        onclick={() => setCategoryFilter("semua")}
      >
        <span>Semua</span>
        <span class="tab-count tabular">{services.length}</span>
      </button>

      {#each visibleCategories as cat (cat.value)}
        {@const active = selectedCategory === cat.value}
        <button
          type="button"
          aria-pressed={active}
          class={["cat-tab touch-target", active && "active"]}
          onclick={() => setCategoryFilter(cat.value)}
        >
          <span
            class="tab-dot"
            style:background={CATEGORY_DOT_COLOR[cat.value]}
            aria-hidden="true"
          ></span>
          <span>{cat.label}</span>
          <span class="tab-count tabular">{categoryCounts.get(cat.value) ?? 0}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if error}
    <ErrorBanner
      variant="empty"
      title="Gagal memuat daftar layanan."
      message={error}
      onretry={loadData}
    />
  {:else if loading}
    <div class="loading-panel" role="status" aria-live="polite" aria-busy="true">
      <span class="loading-spinner" aria-hidden="true"></span>
      <span>Memuat daftar layanan…</span>
    </div>
  {:else if filteredServices.length === 0}
    <EmptyState
      icon={isFiltered ? "search" : "services"}
      title={searchQuery.trim()
        ? `Tidak ada hasil untuk "${searchQuery.trim()}"`
        : selectedCategory !== "semua"
          ? `Tidak ada layanan di kategori ${categoryLabel(selectedCategory)}`
          : "Belum ada layanan."}
      description={isFiltered
        ? !includeInactive
          ? "Tidak ada layanan aktif yang cocok. Reset filter atau pilih Semua."
          : "Tidak ada layanan yang cocok dengan filter atau pencarian saat ini."
        : "Tambahkan layanan pertama seperti Fotocopy A4, Print Warna, atau Jilid."}
    >
      {#snippet action()}
        {#if isFiltered}
          <button type="button" class="btn btn-secondary" onclick={resetFilters}>
            Reset filter
          </button>
        {:else}
          <button type="button" class="btn btn-primary" onclick={openCreate}>
            Tambah layanan
          </button>
        {/if}
      {/snippet}
    </EmptyState>
  {:else}
    <div class="table-section">
      <div class="table-scroll-shell">
        <div
          class={["scroll-shadow scroll-shadow-left", canScrollLeft && "visible"]}
          aria-hidden="true"
        ></div>
        <div
          class={["scroll-shadow scroll-shadow-right", canScrollRight && "visible"]}
          aria-hidden="true"
        ></div>
        <!-- Scrollable table without forced focusable children keeps keyboard scrolling accessible -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          bind:this={tableWrapEl}
          class="tactile-table-wrap"
          role="region"
          aria-label="Tabel daftar layanan"
          tabindex="0"
          onscroll={updateTableScrollState}
        >
          <table class="tactile-table">
            <caption class="sr-only">Daftar layanan dan tarif harga</caption>
            <thead>
              <tr>
                <th scope="col" class="name-col">Layanan</th>
                <th scope="col" class="cat-col">Kategori</th>
                <th scope="col" class="price-col">Harga dasar</th>
                <th scope="col" class="tier-col">Tier grosir</th>
                <th scope="col" class="stock-col">Pemakaian stok</th>
                <th scope="col" class="actions-col">Aksi</th>
              </tr>
            </thead>
            <tbody>
              {#each pagedServices as srv (srv.id)}
                {@const visibleTiers = srv.tiers.slice(0, 2)}
                {@const extraTiers = Math.max(0, srv.tiers.length - 2)}
                {@const visibleUsage = srv.stockUsage.slice(0, 2)}
                {@const extraUsage = Math.max(0, srv.stockUsage.length - 2)}
                <tr class={!srv.active ? "inactive-row" : undefined}>
                  <td class="primary-cell name-col">
                    <div class="service-cell">
                      <span
                        class={["status-dot", srv.active ? "status-active" : "status-inactive"]}
                        title={srv.active ? "Aktif" : "Nonaktif"}
                        aria-hidden="true"
                      ></span>
                      <div class="service-name-wrap">
                        <span class="service-name" title={srv.name}>{srv.name}</span>
                        {#if !srv.active}
                          <span class="status-tag-inactive">Nonaktif</span>
                        {:else}
                          <span class="sr-only">(Aktif)</span>
                        {/if}
                      </div>
                    </div>
                  </td>
                  <td class="cat-col">{categoryLabel(srv.category)}</td>
                  <td class="price-col tabular">{formatRupiah(srv.price)} / {srv.unit}</td>
                  <td class="tier-col">
                    {#if srv.tiers.length === 0}
                      <span class="empty-dash">–</span>
                    {:else}
                      {@const tiersSummary = formatTiersTitle(srv.tiers)}
                      <div class="chip-col" title={tiersSummary}>
                        {#if visibleTiers.length === 1}
                          {@const t0 = visibleTiers[0]}
                          <span class="tactile-badge tactile-badge-accent tabular">
                            ≥{t0.minQty}: {formatRupiah(t0.price)}
                          </span>
                        {:else}
                          {@const t0 = visibleTiers[0]}
                          {@const t1 = visibleTiers[1]}
                          <span class="tactile-badge tactile-badge-accent tabular">
                            ≥{t0.minQty}: {formatRupiah(t0.price)}
                          </span>
                          <div class="chip-tail">
                            <span class="tactile-badge tactile-badge-accent tabular">
                              ≥{t1.minQty}: {formatRupiah(t1.price)}
                            </span>
                            {#if extraTiers > 0}
                              <span
                                class="tactile-badge tactile-badge-more tabular"
                                title={tiersSummary}
                              >
                                +{extraTiers} lagi
                              </span>
                            {/if}
                          </div>
                        {/if}
                      </div>
                    {/if}
                  </td>
                  <td class="stock-col">
                    {#if srv.stockUsage.length === 0}
                      <span class="empty-dash">–</span>
                    {:else}
                      {@const usageSummary = formatUsageTitle(srv.stockUsage)}
                      <div class="chip-col" title={usageSummary}>
                        {#if visibleUsage.length === 1}
                          {@const u0 = visibleUsage[0]}
                          {@const stk0 = stockMap.get(u0.stockItemId)}
                          <span
                            class="tactile-badge tactile-badge-neutral tabular"
                            title={formatUsageItem(u0)}
                          >
                            <span class="badge-truncate">{stk0 ? stk0.name : "Stok"}</span>
                            <span>× {formatQty(u0.qtyPerUnit)}</span>
                          </span>
                        {:else}
                          {@const u0 = visibleUsage[0]}
                          {@const stk0 = stockMap.get(u0.stockItemId)}
                          {@const u1 = visibleUsage[1]}
                          {@const stk1 = stockMap.get(u1.stockItemId)}
                          <span
                            class="tactile-badge tactile-badge-neutral tabular"
                            title={formatUsageItem(u0)}
                          >
                            <span class="badge-truncate">{stk0 ? stk0.name : "Stok"}</span>
                            <span>× {formatQty(u0.qtyPerUnit)}</span>
                          </span>
                          <div class="chip-tail">
                            <span
                              class={[
                                "tactile-badge",
                                "tactile-badge-neutral",
                                "tabular",
                                extraUsage > 0 && "has-more",
                              ]}
                              title={formatUsageItem(u1)}
                            >
                              <span class="badge-truncate">{stk1 ? stk1.name : "Stok"}</span>
                              <span>× {formatQty(u1.qtyPerUnit)}</span>
                            </span>
                            {#if extraUsage > 0}
                              <span
                                class="tactile-badge tactile-badge-more tabular"
                                title={usageSummary}
                              >
                                +{extraUsage} lagi
                              </span>
                            {/if}
                          </div>
                        {/if}
                      </div>
                    {/if}
                  </td>
                  <td class="actions-col">
                    <div class="row-actions">
                      <button
                        type="button"
                        class="table-icon-btn table-icon-edit touch-target"
                        aria-label={`Ubah layanan ${srv.name}`}
                        title={`Ubah layanan ${srv.name}`}
                        onclick={() => openEdit(srv)}
                      >
                        <Icon name="edit" size={14} />
                      </button>
                      <button
                        type="button"
                        class="table-icon-btn table-icon-danger touch-target"
                        aria-label={`Hapus layanan ${srv.name}`}
                        title={`Hapus layanan ${srv.name}`}
                        onclick={() => (deleteTarget = srv)}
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
      </div>

      <Pager bind:page total={filteredServices.length} pageSize={PAGE_SIZE} label="layanan" />
    </div>
  {/if}
</div>

<Modal
  open={formOpen}
  title={editingId ? "Ubah layanan" : "Tambah layanan baru"}
  width="620px"
  closeOnBackdrop={!saving && !isFormDirty}
  onclose={() => {
    if (!saving) formOpen = false;
  }}
>
  <form id="service-form" bind:this={formEl} class="form-stack" onsubmit={handleSave} novalidate>
    <label class="well-field">
      <span class="well-label">Nama layanan</span>
      <input
        type="text"
        class="well-input"
        data-field="name"
        placeholder="Contoh: Fotocopy A4 Hitam Putih"
        bind:value={formName}
        aria-invalid={invalidField === "name" ? "true" : undefined}
        aria-describedby={invalidField === "name" && formError ? "service-form-error" : undefined}
        oninput={() => {
          if (invalidField === "name") invalidField = null;
        }}
        required
      />
    </label>

    <div class="form-row-3">
      <label class="well-field">
        <span class="well-label">Kategori</span>
        <span class="select-wrap">
          <select class="well-select" bind:value={formCategory}>
            {#each SERVICE_CATEGORIES as cat (cat.value)}
              <option value={cat.value}>{cat.label}</option>
            {/each}
          </select>
          <span class="select-chevron" aria-hidden="true">
            <Icon name="chevron-down" size={16} />
          </span>
        </span>
      </label>

      <label class="well-field">
        <span class="well-label">Satuan</span>
        <span class="select-wrap">
          <select class="well-select" bind:value={formUnit}>
            {#each SERVICE_UNITS as u (u.value)}
              <option value={u.value}>{u.label}</option>
            {/each}
          </select>
          <span class="select-chevron" aria-hidden="true">
            <Icon name="chevron-down" size={16} />
          </span>
        </span>
      </label>

      <label class="well-field">
        <span class="well-label">Harga dasar (Rp)</span>
        <input
          type="number"
          min="0"
          step="50"
          class="well-input tabular"
          data-field="price"
          bind:value={formPrice}
          aria-invalid={invalidField === "price" ? "true" : undefined}
          aria-describedby={invalidField === "price" && formError ? "service-form-error" : undefined}
          oninput={() => {
            if (invalidField === "price") invalidField = null;
          }}
          required
        />
      </label>
    </div>

    <label class="checkbox-row">
      <input type="checkbox" bind:checked={formActive} />
      <span>Layanan aktif dan tampil di Kasir</span>
    </label>

    <div class="sub-section">
      <div class="sub-head">
        <div class="sub-head-text">
          <h3 class="sub-title">
            Tier harga grosir <span class="meta-optional">(opsional)</span>
          </h3>
          <p class="sub-desc">Otomatis berlaku bila jumlah pesanan mencapai minimal qty.</p>
        </div>
        <button type="button" class="btn-tactile btn-tactile-compact" onclick={addTierRow}>
          <Icon name="plus" size={14} />
          <span>Tambah tier</span>
        </button>
      </div>

      {#if formTiers.length > 0}
        <div class="sub-list">
          {#each formTiers as tier, i (i)}
            <div class="sub-row">
              <label class="well-field">
                <span class="well-label">Min. qty</span>
                <input
                  type="number"
                  min="2"
                  step="1"
                  class="well-input tabular"
                  data-field={`tier-min-${i}`}
                  bind:value={tier.minQty}
                  aria-invalid={invalidField === `tier-min-${i}` ? "true" : undefined}
                  aria-describedby={invalidField === `tier-min-${i}` && formError ? "service-form-error" : undefined}
                  oninput={() => {
                    if (invalidField === `tier-min-${i}`) invalidField = null;
                  }}
                />
              </label>
              <label class="well-field">
                <span class="well-label">Harga satuan (Rp)</span>
                <input
                  type="number"
                  min="0"
                  step="50"
                  class="well-input tabular"
                  data-field={`tier-price-${i}`}
                  bind:value={tier.price}
                  aria-invalid={invalidField === `tier-price-${i}` ? "true" : undefined}
                  aria-describedby={invalidField === `tier-price-${i}` && formError ? "service-form-error" : undefined}
                  oninput={() => {
                    if (invalidField === `tier-price-${i}`) invalidField = null;
                  }}
                />
              </label>
              <button
                type="button"
                class="row-icon-btn touch-target"
                aria-label={`Hapus tier baris ${i + 1}`}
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
        <div class="sub-head-text">
          <h3 class="sub-title">
            Pemakaian stok otomatis <span class="meta-optional">(opsional)</span>
          </h3>
          <p class="sub-desc">Stok barang berkurang otomatis setiap transaksi layanan ini.</p>
        </div>
        <button type="button" class="btn-tactile btn-tactile-compact" onclick={addUsageRow}>
          <Icon name="plus" size={14} />
          <span>Tambah pemakaian</span>
        </button>
      </div>

      {#if formUsage.length > 0}
        <div class="sub-list">
          {#each formUsage as usage, i (i)}
            <div class="sub-row">
              <label class="well-field">
                <span class="well-label">Item stok</span>
                <span class="select-wrap">
                  <select
                    class="well-select"
                    data-field={`usage-stock-${i}`}
                    bind:value={usage.stockItemId}
                    aria-invalid={invalidField === `usage-stock-${i}` ? "true" : undefined}
                    aria-describedby={invalidField === `usage-stock-${i}` && formError ? "service-form-error" : undefined}
                    onchange={() => {
                      if (invalidField === `usage-stock-${i}`) invalidField = null;
                    }}
                  >
                    {#each stockItems as stk (stk.id)}
                      <option value={stk.id}>{stk.name} ({stk.unit})</option>
                    {/each}
                  </select>
                  <span class="select-chevron" aria-hidden="true">
                    <Icon name="chevron-down" size={16} />
                  </span>
                </span>
              </label>
              <label class="well-field">
                <span class="well-label">Qty per 1 {formUnit}</span>
                <input
                  type="number"
                  min="0.0001"
                  step="any"
                  class="well-input tabular"
                  data-field={`usage-qty-${i}`}
                  bind:value={usage.qtyPerUnit}
                  aria-invalid={invalidField === `usage-qty-${i}` ? "true" : undefined}
                  aria-describedby={invalidField === `usage-qty-${i}` && formError ? "service-form-error" : undefined}
                  oninput={() => {
                    if (invalidField === `usage-qty-${i}`) invalidField = null;
                  }}
                />
              </label>
              <button
                type="button"
                class="row-icon-btn touch-target"
                aria-label={`Hapus pemakaian stok baris ${i + 1}`}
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
      <div id="service-form-error">
        <ErrorBanner message={formError} />
      </div>
    {/if}
  </form>

  {#snippet footer()}
    <button
      type="button"
      class="btn btn-secondary"
      onclick={() => {
        if (!saving) formOpen = false;
      }}
      aria-disabled={saving ? "true" : undefined}
    >
      Batal
    </button>
    <button
      type="submit"
      form="service-form"
      class="btn btn-primary"
      aria-disabled={saving ? "true" : undefined}
    >
      <span class="btn-label-slot">
        {#if saving}
          <span class="btn-label-state">
            <span class="btn-spinner" aria-hidden="true"></span>
            <span>Menyimpan…</span>
          </span>
        {:else}
          <span class="btn-label-state">Simpan layanan</span>
        {/if}
      </span>
    </button>
  {/snippet}
</Modal>

<ConfirmDialog
  open={Boolean(deleteTarget)}
  title={deleteTarget ? `Hapus layanan "${deleteTarget.name}"?` : "Hapus layanan?"}
  message={deleteTarget
    ? `Layanan "${deleteTarget.name}" akan dihapus dari daftar aktif. Transaksi lama tetap aman tersimpan.`
    : ""}
  confirmLabel="Hapus layanan"
  danger={true}
  busy={deleteBusy}
  onconfirm={handleDeleteConfirm}
  oncancel={() => {
    if (!deleteBusy) deleteTarget = null;
  }}
/>

<style>
  .layanan-page {
    --layanan-focus-ring: var(--focus-ring, var(--text-muted));
    --layanan-well-bg: var(--bg-hover);
    --layanan-well-focus: var(--bg-active);
    --layanan-modal-well-bg: var(--bg-hover);
    --layanan-modal-well-focus: var(--bg-active);
    --layanan-btn-bg: var(--bg-surface);
    --layanan-btn-hover: var(--bg-hover);
    --layanan-btn-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --layanan-primary-shadow: 0 0 0 1px var(--bg-app);
    --layanan-table-shadow: 0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent);
    --layanan-badge-shadow:
      0 1px 2px 0 color-mix(in srgb, currentColor 16%, transparent),
      0 0 0 1px color-mix(in srgb, currentColor 14%, transparent);
    --layanan-badge-accent-bg: var(--accent-soft);

    width: 100%;
    max-width: 1200px;
    margin: 0 auto;
    padding: var(--space-6) var(--space-5) var(--space-8);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  :global(:root[data-theme="gelap"]) .layanan-page,
  :global(:root[data-theme="malam"]) .layanan-page {
    --layanan-well-bg: var(--bg-subtle);
    --layanan-well-focus: var(--bg-hover);
    --layanan-modal-well-bg: var(--bg-subtle);
    --layanan-modal-well-focus: var(--bg-hover);
    --layanan-btn-bg: var(--bg-hover);
    --layanan-btn-hover: var(--bg-active);
    --layanan-btn-shadow:
      0 0 0 0.5px var(--border-strong),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --layanan-primary-shadow:
      0 0 0 0.5px var(--accent-solid),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --layanan-table-shadow: 0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --layanan-badge-shadow:
      0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --layanan-badge-accent-bg: color-mix(in srgb, var(--accent) 16%, var(--bg-surface));
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .layanan-page {
      --layanan-well-bg: var(--bg-subtle);
      --layanan-well-focus: var(--bg-hover);
      --layanan-modal-well-bg: var(--bg-subtle);
      --layanan-modal-well-focus: var(--bg-hover);
      --layanan-btn-bg: var(--bg-hover);
      --layanan-btn-hover: var(--bg-active);
      --layanan-btn-shadow:
        0 0 0 0.5px var(--border-strong),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --layanan-primary-shadow:
        0 0 0 0.5px var(--accent-solid),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --layanan-table-shadow: 0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --layanan-badge-shadow:
        0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --layanan-badge-accent-bg: color-mix(in srgb, var(--accent) 16%, var(--bg-surface));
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
    outline: 2px solid var(--layanan-focus-ring);
    outline-offset: 2px;
  }

  .btn-tactile-primary {
    background: var(--accent-solid);
    color: var(--accent-contrast);
    box-shadow: var(--layanan-primary-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .btn-tactile-primary:hover:not(:disabled) {
      background: var(--accent-solid-hover);
    }
  }

  .btn-tactile-compact {
    min-height: 32px;
    padding: 6px 10px 6px 8px;
    background: var(--modal-btn-bg, var(--bg-surface));
    color: var(--text-primary);
    box-shadow: var(--modal-btn-shadow, var(--layanan-btn-shadow));
  }

  @media (hover: hover) and (pointer: fine) {
    .btn-tactile-compact:hover:not(:disabled) {
      background: var(--modal-btn-hover, var(--bg-hover));
    }
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .toolbar-search-group {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    flex: 1 1 280px;
    min-width: 0;
  }

  .search-well {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex: 1 1 220px;
    min-width: 0;
    max-width: 380px;
    min-height: 36px;
    padding: 0 var(--space-2) 0 var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: var(--layanan-well-bg);
    color: var(--text-muted);
    transition: background-color 150ms var(--ease-out);
  }

  .result-count {
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
    color: var(--text-secondary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .category-tabs {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
  }

  .cat-tab {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    padding: 4px 10px;
    border: 0;
    border-radius: var(--radius-full);
    background: var(--layanan-btn-bg);
    box-shadow: var(--layanan-btn-shadow);
    color: var(--text-secondary);
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
    white-space: nowrap;
    user-select: none;
    transition:
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .cat-tab:active {
    transform: scale(0.97);
  }

  .cat-tab:focus-visible {
    outline: 2px solid var(--layanan-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .cat-tab:hover:not(.active) {
      background: var(--layanan-btn-hover);
      color: var(--text-primary);
    }
  }

  .cat-tab.active {
    background: var(--accent-soft);
    color: var(--text-primary);
    box-shadow:
      0 0 0 1px var(--accent-border),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 18%, transparent);
  }

  .tab-dot {
    width: 6px;
    height: 6px;
    border-radius: var(--radius-full);
    flex-shrink: 0;
  }

  .tab-count {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-muted);
  }

  .cat-tab.active .tab-count {
    color: var(--text-secondary);
  }

  .search-well:focus-within {
    background: var(--layanan-well-focus);
  }

  .search-well:has(.search-input:focus-visible) {
    box-shadow: 0 0 0 2px var(--layanan-focus-ring);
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
    outline: 2px solid var(--layanan-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .search-clear:hover {
      background: var(--bg-surface);
      color: var(--text-primary);
    }
  }

  .segmented {
    --seg-indicator-bg: var(--layanan-btn-bg);
    --seg-indicator-shadow: var(--layanan-btn-shadow);
    display: inline-grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    align-items: center;
    gap: 4px;
    min-height: 36px;
    padding: 4px;
    border-radius: var(--radius-full);
    background: var(--layanan-well-bg);
    flex-shrink: 0;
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
    outline: 2px solid var(--layanan-focus-ring);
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
    animation: layanan-spin 650ms linear infinite;
  }

  @keyframes layanan-spin {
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

  .table-section {
    display: flex;
    flex-direction: column;
  }

  .table-scroll-shell {
    position: relative;
    width: 100%;
    min-width: 0;
  }

  .scroll-shadow {
    position: absolute;
    top: 1px;
    bottom: 1px;
    width: 24px;
    pointer-events: none;
    z-index: 2;
    opacity: 0;
    transition: opacity 150ms var(--ease-out);
  }

  .scroll-shadow.visible {
    opacity: 1;
  }

  .scroll-shadow-left {
    left: 1px;
    border-top-left-radius: var(--radius-md);
    border-bottom-left-radius: var(--radius-md);
    background: linear-gradient(
      to right,
      color-mix(in srgb, var(--backdrop) 46%, transparent),
      transparent
    );
  }

  .scroll-shadow-right {
    right: 1px;
    border-top-right-radius: var(--radius-md);
    border-bottom-right-radius: var(--radius-md);
    background: linear-gradient(
      to left,
      color-mix(in srgb, var(--backdrop) 46%, transparent),
      transparent
    );
  }

  .tactile-table-wrap {
    width: 100%;
    overflow-x: auto;
    border: 0.5px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--layanan-table-shadow);
  }

  .tactile-table-wrap:focus-visible {
    outline: 2px solid var(--layanan-focus-ring);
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
    padding: 7px 10px;
    text-align: left;
    vertical-align: middle;
    border-bottom: 0.5px solid var(--border);
    white-space: nowrap;
  }

  .tactile-table th {
    height: 38px;
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
  }

  .tactile-table td {
    height: 52px;
    color: var(--text-secondary);
  }

  .tactile-table td.name-col {
    white-space: normal;
    min-width: 155px;
  }

  .tactile-table td.actions-col {
    padding: 6px 8px;
  }

  .tactile-table th + th,
  .tactile-table td + td {
    border-left: 0.5px solid var(--border);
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

    :global(:root[data-theme="gelap"]) .tactile-table tbody tr:hover,
    :global(:root[data-theme="malam"]) .tactile-table tbody tr:hover {
      background: var(--bg-subtle);
    }
  }

  .inactive-row td:not(.actions-col) {
    color: var(--text-muted);
    transition: color 150ms var(--ease-out);
  }

  .inactive-row td.primary-cell {
    color: var(--text-secondary);
  }

  .inactive-row td:not(.actions-col) .tactile-badge {
    opacity: 0.78;
    transition: opacity 150ms var(--ease-out);
  }

  .inactive-row:hover td.primary-cell,
  .inactive-row:focus-within td.primary-cell {
    color: var(--text-primary);
  }

  .inactive-row:hover td:not(.actions-col) .tactile-badge,
  .inactive-row:focus-within td:not(.actions-col) .tactile-badge {
    opacity: 1;
  }

  .service-cell {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    min-width: 0;
  }

  .service-name-wrap {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 3px 6px;
    min-width: 0;
    flex: 1;
  }

  .service-name {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    white-space: normal;
    overflow-wrap: anywhere;
    line-height: 18px;
    max-height: 36px;
    flex: 0 1 auto;
    min-width: 0;
  }

  .status-tag-inactive {
    display: inline-flex;
    align-items: center;
    height: 18px;
    padding: 0 6px;
    border-radius: var(--radius-full);
    background: var(--bg-subtle);
    color: var(--text-secondary);
    box-shadow: 0 0 0 0.5px var(--border-strong);
    font-size: 11px;
    font-weight: 500;
    line-height: 16px;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tabular {
    font-variant-numeric: tabular-nums;
  }

  .empty-dash {
    color: var(--text-muted);
  }

  .chip-col {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
  }

  .chip-tail {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex-wrap: nowrap;
    max-width: 100%;
  }

  .tactile-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 20px;
    padding: 0 7px;
    border-radius: var(--radius-full);
    font-size: 12px;
    font-weight: 500;
    line-height: 20px;
    white-space: nowrap;
  }

  .tactile-badge-accent {
    background: var(--layanan-badge-accent-bg);
    color: var(--accent);
    box-shadow: var(--layanan-badge-shadow);
  }

  .tactile-badge-neutral {
    background: var(--layanan-btn-bg);
    color: var(--text-secondary);
    box-shadow: var(--layanan-btn-shadow);
  }

  .tactile-badge-more {
    background: var(--bg-subtle);
    color: var(--text-secondary);
    box-shadow: 0 0 0 0.5px var(--border-strong);
    flex-shrink: 0;
  }

  .badge-truncate {
    display: inline-block;
    max-width: 12ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tactile-badge.has-more .badge-truncate {
    max-width: 9ch;
  }

  @media (min-width: 1180px) {
    .badge-truncate {
      max-width: 16ch;
    }

    .tactile-badge.has-more .badge-truncate {
      max-width: 12ch;
    }
  }

  .status-dot {
    width: 8px;
    height: 8px;
    margin-top: 5px;
    border-radius: var(--radius-full);
    background: currentColor;
    flex-shrink: 0;
  }

  .status-active {
    color: var(--success);
  }

  .status-inactive {
    color: var(--text-muted);
  }

  .actions-col {
    width: 1%;
    white-space: nowrap;
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .table-icon-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: none;
    border-radius: var(--radius-full);
    user-select: none;
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out);
  }

  .table-icon-btn:active {
    transform: scale(0.92);
  }

  .table-icon-btn:focus-visible {
    outline: 2px solid var(--layanan-focus-ring);
    outline-offset: 2px;
  }

  .table-icon-edit {
    background: var(--layanan-btn-bg);
    color: var(--text-primary);
    box-shadow: var(--layanan-btn-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .table-icon-edit:hover {
      background: var(--layanan-btn-hover);
    }
  }

  .table-icon-danger {
    background: transparent;
    color: var(--danger);
  }

  @media (hover: hover) and (pointer: fine) {
    .table-icon-danger:hover {
      background: var(--danger-soft);
    }

    :global(:root[data-theme="gelap"]) .table-icon-danger:hover,
    :global(:root[data-theme="malam"]) .table-icon-danger:hover {
      background: color-mix(in srgb, var(--danger) 18%, var(--bg-surface));
    }
  }

  @media (max-width: 1160px) {
    .tactile-table th,
    .tactile-table td {
      padding: 6px 8px;
    }

    .tactile-table td.actions-col {
      padding: 6px;
    }
  }

  /* Modal form styles */
  .form-stack {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .form-row-3 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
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

  .well-input,
  .well-select {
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

  .well-input:focus,
  .well-select:focus {
    background: var(--modal-well-focus, var(--bg-active));
    outline: none;
    box-shadow: 0 0 0 2px var(--modal-focus-ring, var(--text-muted));
  }

  .well-input[aria-invalid="true"],
  .well-select[aria-invalid="true"] {
    box-shadow: 0 0 0 1px var(--danger);
  }

  .well-input[aria-invalid="true"]:focus,
  .well-select[aria-invalid="true"]:focus {
    box-shadow: 0 0 0 2px var(--danger);
  }

  .select-wrap {
    position: relative;
    display: block;
    width: 100%;
  }

  .well-select {
    appearance: none;
    padding-right: 32px;
    cursor: pointer;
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

  .checkbox-row {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 36px;
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-primary);
    cursor: pointer;
    user-select: none;
  }

  .sub-section {
    border-top: 0.5px solid var(--border);
    padding-top: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .sub-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    flex-wrap: wrap;
  }

  .sub-head-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    flex: 1;
  }

  .sub-title {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-primary);
  }

  .meta-optional {
    color: var(--text-muted);
  }

  .sub-desc {
    font-size: 12px;
    font-weight: 500;
    line-height: 16px;
    color: var(--text-secondary);
  }

  .sub-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .sub-row {
    display: grid;
    grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: end;
  }

  .row-icon-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--danger);
    transition:
      background-color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .row-icon-btn:active {
    transform: scale(0.92);
  }

  .row-icon-btn:focus-visible {
    outline: 2px solid var(--layanan-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .row-icon-btn:hover {
      background: var(--danger-soft);
    }

    :global(:root[data-theme="gelap"]) .row-icon-btn:hover,
    :global(:root[data-theme="malam"]) .row-icon-btn:hover {
      background: color-mix(in srgb, var(--danger) 18%, var(--bg-surface));
    }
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
    animation: layanan-spin 650ms linear infinite;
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
    .well-select {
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
      gap: 18px;
    }

    .cat-tab {
      min-height: 44px;
      padding: 6px 12px;
    }
  }

  @media screen and (max-width: 47.99rem) {
    .layanan-page {
      padding: var(--space-5);
    }

    .page-head {
      flex-direction: column;
      align-items: stretch;
      gap: var(--space-3);
    }

    .page-subtitle {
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

    .toolbar {
      flex-direction: column;
      align-items: stretch;
    }

    .toolbar-search-group {
      flex: 0 0 auto;
      flex-direction: column;
      align-items: stretch;
      gap: var(--space-2);
    }

    .search-well {
      max-width: none;
      flex: 0 0 auto;
      min-height: 44px;
      background: var(--bg-surface);
      box-shadow: var(--layanan-btn-shadow);
    }

    :global(:root[data-theme="gelap"]) .search-well,
    :global(:root[data-theme="malam"]) .search-well {
      background: var(--layanan-well-bg);
      box-shadow: none;
    }

    @media (prefers-color-scheme: dark) {
      :global(:root:not([data-theme])) .search-well {
        background: var(--layanan-well-bg);
        box-shadow: none;
      }
    }

    .search-input {
      font-size: 16px;
      line-height: 24px;
    }

    .result-count {
      font-size: 14px;
      line-height: 20px;
    }

    .cat-tab {
      font-size: 14px;
      line-height: 20px;
    }

    .tab-count {
      font-size: 13px;
    }

    .segmented {
      width: 100%;
      min-height: 42px;
    }

    .segmented-option {
      flex: 1;
      min-height: 34px;
      font-size: 14px;
    }

    .tactile-table th,
    .tactile-table td {
      height: 44px;
      font-size: 15px;
      line-height: 24px;
    }

    .service-name {
      line-height: 22px;
      max-height: 44px;
    }

    .tactile-badge {
      height: 22px;
      font-size: 14px;
    }

    .form-row-3,
    .sub-row {
      grid-template-columns: 1fr;
    }

    .well-label,
    .checkbox-row,
    .sub-title {
      font-size: 15px;
      line-height: 24px;
    }

    .sub-desc {
      font-size: 14px;
      line-height: 20px;
    }

    .well-input,
    .well-select {
      min-height: 44px;
      font-size: 16px;
      line-height: 24px;
    }

    .checkbox-row {
      min-height: 44px;
    }

    .row-icon-btn {
      width: 44px;
      height: 44px;
      justify-self: end;
    }
  }
</style>
