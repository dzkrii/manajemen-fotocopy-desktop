<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { PaymentMethod, Service, ServiceCategory, Transaction } from "$lib/types";
  import {
    PAYMENT_METHODS,
    SERVICE_CATEGORIES,
    categoryLabel,
    extractErrorMessage,
    formatRupiah,
    resolveEffectiveUnitPrice,
  } from "$lib/utils/format";
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  interface CartEntry {
    service: Service;
    qty: number;
  }

  let services = $state<Service[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);

  let searchQuery = $state("");
  let selectedCategory = $state<ServiceCategory | "semua">("semua");
  let highlightedIndex = $state(0);

  let cart = $state<CartEntry[]>([]);
  let customerName = $state("");
  let note = $state("");
  let paymentMethod = $state<PaymentMethod>("tunai");
  let paidInput = $state("");

  let submitting = $state(false);
  let submitError = $state<string | null>(null);
  let lastSuccess = $state<Transaction | null>(null);

  let searchEl = $state<HTMLInputElement | null>(null);
  let paidEl = $state<HTMLInputElement | null>(null);

  const filteredServices = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    return services.filter((s) => {
      if (selectedCategory !== "semua" && s.category !== selectedCategory) return false;
      if (!q) return true;
      return (
        s.name.toLowerCase().includes(q) ||
        categoryLabel(s.category).toLowerCase().includes(q) ||
        s.unit.toLowerCase().includes(q)
      );
    });
  });

  const cartLines = $derived.by(() =>
    cart.map((entry) => {
      const { unitPrice, appliedTier } = resolveEffectiveUnitPrice(entry.service, entry.qty);
      return {
        ...entry,
        unitPrice,
        appliedTier,
        subtotal: unitPrice * entry.qty,
      };
    }),
  );

  const totalAmount = $derived(cartLines.reduce((sum, line) => sum + line.subtotal, 0));
  const totalItemsCount = $derived(cart.reduce((sum, item) => sum + item.qty, 0));

  const paidAmount = $derived.by(() => {
    const digits = paidInput.replaceAll(/[^\d]/g, "");
    if (!digits) return 0;
    const n = Number.parseInt(digits, 10);
    return Number.isFinite(n) ? n : 0;
  });

  const changeAmount = $derived(paidAmount - totalAmount);
  const canSubmit = $derived(cart.length > 0 && paidAmount >= totalAmount && !submitting);

  $effect(() => {
    // Keep highlighted index within filtered list bounds
    if (highlightedIndex >= filteredServices.length) {
      highlightedIndex = Math.max(0, filteredServices.length - 1);
    }
  });

  $effect(() => {
    // Non-cash methods default to exact total automatically
    if (paymentMethod !== "tunai") {
      paidInput = totalAmount > 0 ? String(totalAmount) : "";
    }
  });

  async function loadServices() {
    loading = true;
    loadError = null;
    try {
      services = await api.servicesList(false);
    } catch (err) {
      loadError = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    loadServices();
    searchEl?.focus();
  });

  function addToCart(service: Service) {
    submitError = null;
    const existing = cart.find((c) => c.service.id === service.id);
    if (existing) {
      cart = cart.map((c) => (c.service.id === service.id ? { ...c, qty: c.qty + 1 } : c));
    } else {
      cart = [...cart, { service, qty: 1 }];
    }
  }

  function updateQty(serviceId: string, nextQty: number) {
    submitError = null;
    if (!Number.isFinite(nextQty) || nextQty <= 0) {
      cart = cart.filter((c) => c.service.id !== serviceId);
      return;
    }
    const clamped = Math.min(1_000_000, Math.round(nextQty));
    cart = cart.map((c) => (c.service.id === serviceId ? { ...c, qty: clamped } : c));
  }

  function removeFromCart(serviceId: string) {
    submitError = null;
    cart = cart.filter((c) => c.service.id !== serviceId);
  }

  function clearCart() {
    cart = [];
    customerName = "";
    note = "";
    paidInput = "";
    submitError = null;
  }

  function setQuickCash(amount: number) {
    submitError = null;
    paidInput = String(amount);
  }

  async function handleCheckout() {
    if (submitting) return;
    if (cart.length === 0) {
      submitError = "Keranjang masih kosong. Pilih layanan terlebih dahulu.";
      searchEl?.focus();
      return;
    }
    if (paidAmount < totalAmount) {
      submitError = `Nominal bayar kurang ${formatRupiah(totalAmount - paidAmount)}.`;
      paidEl?.focus();
      return;
    }

    submitting = true;
    submitError = null;

    try {
      const trx = await api.transactionCreate({
        customerName: customerName.trim() || undefined,
        note: note.trim() || undefined,
        paymentMethod,
        paid: paidAmount,
        items: cart.map((c) => ({
          serviceId: c.service.id,
          qty: c.qty,
        })),
      });

      lastSuccess = trx;
      clearCart();
      paymentMethod = "tunai";
      toast.success(
        `Transaksi ${trx.number} berhasil`,
        `Total ${formatRupiah(trx.total)} • Kembalian ${formatRupiah(trx.change)}`,
      );
      queueMicrotask(() => searchEl?.focus());
    } catch (err) {
      submitError = extractErrorMessage(err);
      toast.error("Gagal menyimpan transaksi", submitError);
    } finally {
      submitting = false;
    }
  }

  function handleSearchKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (filteredServices.length > 0) {
        highlightedIndex = (highlightedIndex + 1) % filteredServices.length;
      }
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      if (filteredServices.length > 0) {
        highlightedIndex =
          (highlightedIndex - 1 + filteredServices.length) % filteredServices.length;
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      const target = filteredServices[highlightedIndex] ?? filteredServices[0];
      if (target) {
        addToCart(target);
      }
    } else if (e.key === "Escape" && searchQuery) {
      e.preventDefault();
      searchQuery = "";
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      handleCheckout();
      return;
    }

    if (e.key === "F2") {
      e.preventDefault();
      searchEl?.focus();
      searchEl?.select();
      return;
    }

    if (e.key === "/" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const activeTag = document.activeElement?.tagName;
      if (activeTag !== "INPUT" && activeTag !== "TEXTAREA" && activeTag !== "SELECT") {
        e.preventDefault();
        searchEl?.focus();
        searchEl?.select();
      }
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="pos-layout">
  <!-- Katalog Layanan -->
  <section class="catalog-pane" aria-label="Katalog layanan">
    <header class="catalog-header">
      <div>
        <h1 class="page-title">Kasir</h1>
        <p class="page-subtitle">
          Tekan <span class="kbd">Enter</span> untuk tambah layanan, <span class="kbd">Ctrl+Enter</span> untuk bayar
        </p>
      </div>
      <button
        type="button"
        class="btn btn-secondary btn-sm"
        onclick={loadServices}
        disabled={loading}
      >
        <Icon name="refresh" size={14} />
        Muat Ulang
      </button>
    </header>

    <div class="catalog-controls">
      <div class="search-box">
        <span class="search-icon" aria-hidden="true">
          <Icon name="search" size={16} />
        </span>
        <input
          bind:this={searchEl}
          type="search"
          class="input search-input"
          placeholder="Cari layanan fotocopy, print, jilid... (/ atau F2)"
          aria-label="Cari layanan"
          bind:value={searchQuery}
          onkeydown={handleSearchKeydown}
        />
      </div>

      <div class="category-bar" role="tablist" aria-label="Filter kategori layanan">
        <button
          type="button"
          role="tab"
          aria-selected={selectedCategory === "semua"}
          class={["cat-pill", selectedCategory === "semua" && "active"]}
          onclick={() => (selectedCategory = "semua")}
        >
          Semua
        </button>
        {#each SERVICE_CATEGORIES as cat (cat.value)}
          <button
            type="button"
            role="tab"
            aria-selected={selectedCategory === cat.value}
            class={["cat-pill", selectedCategory === cat.value && "active"]}
            onclick={() => (selectedCategory = cat.value)}
          >
            {cat.label}
          </button>
        {/each}
      </div>
    </div>

    {#if loadError}
      <ErrorBanner message={loadError} onretry={loadServices} />
    {:else if loading}
      <div class="loading-box">Memuat daftar layanan...</div>
    {:else if filteredServices.length === 0}
      <EmptyState
        title="Layanan tidak ditemukan"
        description={searchQuery || selectedCategory !== "semua"
          ? "Coba ubah kata kunci pencarian atau pilih kategori Semua."
          : "Belum ada layanan aktif. Tambahkan layanan di menu Layanan & Harga."}
      >
        {#snippet action()}
          {#if searchQuery || selectedCategory !== "semua"}
            <button
              type="button"
              class="btn btn-secondary btn-sm"
              onclick={() => {
                searchQuery = "";
                selectedCategory = "semua";
                searchEl?.focus();
              }}
            >
              Reset Filter
            </button>
          {:else}
            <a href="/layanan" class="btn btn-primary btn-sm">Kelola Layanan</a>
          {/if}
        {/snippet}
      </EmptyState>
    {:else}
      <div class="service-grid">
        {#each filteredServices as service, idx (service.id)}
          {@const inCart = cart.find((c) => c.service.id === service.id)}
          {@const isHighlighted = idx === highlightedIndex}
          <button
            type="button"
            class={[
              "service-card",
              isHighlighted && "highlighted",
              inCart && "in-cart",
            ]}
            onclick={() => {
              highlightedIndex = idx;
              addToCart(service);
            }}
          >
            <div class="service-card-top">
              <span class="badge badge-neutral">{categoryLabel(service.category)}</span>
              {#if inCart}
                <span class="badge badge-accent tabular">{inCart.qty} di keranjang</span>
              {/if}
            </div>

            <div class="service-name wrap-anywhere" title={service.name}>
              {service.name}
            </div>

            <div class="service-card-bottom">
              <div class="service-price tabular">
                {formatRupiah(service.price)}
                <span class="service-unit">/ {service.unit}</span>
              </div>
              {#if service.tiers.length > 0}
                {@const lowestTier = service.tiers[service.tiers.length - 1]}
                <div class="service-tier-hint tabular">
                  Grosir ≥{service.tiers[0].minQty}: {formatRupiah(service.tiers[0].price)}
                  {#if service.tiers.length > 1}
                    (s.d. {formatRupiah(lowestTier.price)})
                  {/if}
                </div>
              {/if}
            </div>
          </button>
        {/each}
      </div>
    {/if}
  </section>

  <!-- Keranjang & Pembayaran -->
  <aside class="cart-pane card" aria-label="Keranjang dan pembayaran">
    <div class="cart-header">
      <div>
        <h2 class="cart-title">Keranjang</h2>
        <span class="cart-count tabular">
          {cart.length} item ({totalItemsCount} unit)
        </span>
      </div>
      {#if cart.length > 0}
        <button type="button" class="btn btn-ghost btn-sm" onclick={clearCart}>
          Kosongkan
        </button>
      {/if}
    </div>

    {#if lastSuccess}
      <div class="success-banner" role="status">
        <div class="success-banner-main">
          <div class="success-title">
            <Icon name="check" size={16} />
            <span>Transaksi tersimpan: <span class="mono">{lastSuccess.number}</span></span>
          </div>
          <div class="success-meta tabular">
            Total {formatRupiah(lastSuccess.total)} • Bayar {formatRupiah(lastSuccess.paid)} •
            Kembalian <strong>{formatRupiah(lastSuccess.change)}</strong>
          </div>
        </div>
        <button
          type="button"
          class="btn btn-ghost btn-sm"
          aria-label="Tutup ringkasan transaksi"
          onclick={() => (lastSuccess = null)}
        >
          <Icon name="close" size={14} />
        </button>
      </div>
    {/if}

    <div class="cart-items-wrap">
      {#if cartLines.length === 0}
        <div class="cart-empty">
          <p class="cart-empty-title">Keranjang masih kosong</p>
          <p class="cart-empty-sub">
            Klik layanan di sebelah kiri atau ketik nama layanan lalu tekan <span class="kbd">Enter</span>.
          </p>
        </div>
      {:else}
        <ul class="cart-list">
          {#each cartLines as line (line.service.id)}
            <li class="cart-row">
              <div class="cart-row-info">
                <div class="cart-row-name wrap-anywhere">{line.service.name}</div>
                <div class="cart-row-price tabular">
                  {#if line.appliedTier}
                    <span class="price-strike">{formatRupiah(line.service.price)}</span>
                    <strong class="price-tier-active">{formatRupiah(line.unitPrice)}</strong>
                    <span class="badge badge-success">Tier ≥{line.appliedTier.minQty}</span>
                  {:else}
                    <span>{formatRupiah(line.unitPrice)}</span>
                  {/if}
                  <span class="text-muted">/ {line.service.unit}</span>
                </div>
              </div>

              <div class="cart-row-controls">
                <div class="qty-stepper">
                  <button
                    type="button"
                    class="qty-btn"
                    aria-label={`Kurangi jumlah ${line.service.name}`}
                    onclick={() => updateQty(line.service.id, line.qty - 1)}
                  >
                    <Icon name="minus" size={14} />
                  </button>
                  <input
                    type="number"
                    min="1"
                    step="1"
                    class="qty-input tabular"
                    aria-label={`Jumlah ${line.service.name}`}
                    value={line.qty}
                    oninput={(e) => {
                      const val = Number.parseInt(e.currentTarget.value, 10);
                      if (Number.isFinite(val) && val > 0) {
                        updateQty(line.service.id, val);
                      }
                    }}
                    onblur={(e) => {
                      const val = Number.parseInt(e.currentTarget.value, 10);
                      if (!Number.isFinite(val) || val <= 0) {
                        e.currentTarget.value = String(line.qty);
                      }
                    }}
                  />
                  <button
                    type="button"
                    class="qty-btn"
                    aria-label={`Tambah jumlah ${line.service.name}`}
                    onclick={() => updateQty(line.service.id, line.qty + 1)}
                  >
                    <Icon name="plus" size={14} />
                  </button>
                </div>

                <div class="cart-row-subtotal tabular">
                  {formatRupiah(line.subtotal)}
                </div>

                <button
                  type="button"
                  class="btn btn-ghost btn-sm remove-btn"
                  aria-label={`Hapus ${line.service.name} dari keranjang`}
                  onclick={() => removeFromCart(line.service.id)}
                >
                  <Icon name="trash" size={15} />
                </button>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <div class="checkout-section">
      <div class="optional-fields">
        <label class="field">
          <span class="field-label">Pelanggan (opsional)</span>
          <input
            type="text"
            class="input"
            placeholder="Nama pelanggan / instansi"
            bind:value={customerName}
          />
        </label>
        <label class="field">
          <span class="field-label">Catatan (opsional)</span>
          <input
            type="text"
            class="input"
            placeholder="Misal: jilid mika biru"
            bind:value={note}
          />
        </label>
      </div>

      <div class="total-box">
        <span class="total-label">Total Tagihan</span>
        <span class="total-value tabular">{formatRupiah(totalAmount)}</span>
      </div>

      <div class="field">
        <span class="field-label">Metode Pembayaran</span>
        <div class="method-group" role="radiogroup" aria-label="Metode pembayaran">
          {#each PAYMENT_METHODS as method (method.value)}
            <button
              type="button"
              role="radio"
              aria-checked={paymentMethod === method.value}
              class={["method-btn", paymentMethod === method.value && "active"]}
              onclick={() => {
                paymentMethod = method.value;
                submitError = null;
              }}
            >
              {method.label}
            </button>
          {/each}
        </div>
      </div>

      <div class="field">
        <div class="paid-label-row">
          <label for="paid-input" class="field-label">Nominal Bayar (Rp)</label>
          {#if totalAmount > 0 && paymentMethod === "tunai"}
            <button
              type="button"
              class="link-btn"
              onclick={() => setQuickCash(totalAmount)}
            >
              Uang Pas
            </button>
          {/if}
        </div>
        <input
          id="paid-input"
          bind:this={paidEl}
          type="text"
          inputmode="numeric"
          class="input paid-input tabular"
          placeholder="0"
          bind:value={paidInput}
          oninput={() => (submitError = null)}
        />
        {#if paymentMethod === "tunai" && totalAmount > 0}
          <div class="quick-cash-row">
            <button type="button" class="quick-chip tabular" onclick={() => setQuickCash(totalAmount)}>
              Pas
            </button>
            {#each [10_000, 20_000, 50_000, 100_000] as bill (bill)}
              <button type="button" class="quick-chip tabular" onclick={() => setQuickCash(bill)}>
                {formatRupiah(bill)}
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="change-row">
        {#if totalAmount === 0}
          <span class="text-muted">Kembalian</span>
          <span class="tabular text-muted">Rp 0</span>
        {:else if changeAmount >= 0}
          <span class="change-label-ok">Kembalian</span>
          <span class="change-val-ok tabular">{formatRupiah(changeAmount)}</span>
        {:else}
          <span class="change-label-short">Kurang Bayar</span>
          <span class="change-val-short tabular">{formatRupiah(Math.abs(changeAmount))}</span>
        {/if}
      </div>

      {#if submitError}
        <div class="inline-error" role="alert">{submitError}</div>
      {/if}

      <button
        type="button"
        class="btn btn-primary btn-lg checkout-btn"
        disabled={!canSubmit}
        onclick={handleCheckout}
      >
        {submitting ? "Menyimpan Transaksi..." : "Selesaikan Transaksi (Ctrl+Enter)"}
      </button>
    </div>
  </aside>
</div>

<style>
  .pos-layout {
    display: grid;
    grid-template-columns: minmax(0, 1.45fr) minmax(350px, 1fr);
    gap: var(--space-4);
    padding: var(--space-4) var(--space-5);
    min-height: 100vh;
    align-items: start;
  }

  .catalog-pane {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .catalog-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    flex-wrap: wrap;
  }

  .catalog-controls {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .search-box {
    position: relative;
    display: flex;
    align-items: center;
  }

  .search-icon {
    position: absolute;
    left: 12px;
    color: var(--text-muted);
    display: inline-flex;
    pointer-events: none;
  }

  .search-input {
    padding-left: 36px;
    min-height: 40px;
    font-size: var(--text-base);
  }

  .category-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .cat-pill {
    padding: 5px 12px;
    border-radius: var(--radius-full);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: 600;
  }

  @media (hover: hover) and (pointer: fine) {
    .cat-pill:hover:not(.active) {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .cat-pill.active {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--accent-contrast);
  }

  .loading-box {
    padding: var(--space-8);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .service-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(195px, 1fr));
    gap: var(--space-3);
  }

  .service-card {
    text-align: left;
    padding: var(--space-3);
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
    background: var(--bg-surface);
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: 118px;
    min-width: 0;
    box-shadow: var(--shadow-sm);
    transition: border-color 120ms ease, transform 100ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .service-card:hover {
      border-color: var(--accent);
      background: var(--bg-subtle);
    }
  }

  .service-card:active {
    transform: scale(0.985);
  }

  .service-card.highlighted {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .service-card.in-cart {
    border-color: var(--accent-border);
  }

  .service-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    flex-wrap: wrap;
  }

  .service-name {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.35;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .service-card-bottom {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .service-price {
    font-size: var(--text-base);
    font-weight: 700;
    color: var(--text-primary);
  }

  .service-unit {
    font-size: var(--text-xs);
    font-weight: 500;
    color: var(--text-muted);
  }

  .service-tier-hint {
    font-size: 11px;
    color: var(--success);
    font-weight: 600;
  }

  /* Cart Pane */
  .cart-pane {
    position: sticky;
    top: var(--space-4);
    display: flex;
    flex-direction: column;
    max-height: calc(100vh - 32px);
    overflow: hidden;
  }

  .cart-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .cart-title {
    font-size: var(--text-lg);
    font-weight: 700;
  }

  .cart-count {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .success-banner {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    background: var(--success-soft);
    border-bottom: 1px solid var(--success-border);
    color: var(--success);
    font-size: var(--text-xs);
  }

  .success-banner-main {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .success-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 700;
    font-size: var(--text-sm);
  }

  .success-meta {
    color: var(--text-primary);
  }

  .cart-items-wrap {
    flex: 1;
    min-height: 150px;
    overflow-y: auto;
    padding: var(--space-3) var(--space-4);
  }

  .cart-empty {
    padding: var(--space-6) var(--space-3);
    text-align: center;
    color: var(--text-muted);
  }

  .cart-empty-title {
    font-weight: 600;
    color: var(--text-secondary);
    font-size: var(--text-sm);
  }

  .cart-empty-sub {
    font-size: var(--text-xs);
    margin-top: 4px;
    line-height: 1.5;
  }

  .cart-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .cart-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: var(--space-3);
    border-bottom: 1px solid var(--border);
  }

  .cart-row:last-child {
    border-bottom: none;
    padding-bottom: 0;
  }

  .cart-row-info {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }

  .cart-row-name {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .cart-row-price {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .price-strike {
    text-decoration: line-through;
    color: var(--text-muted);
  }

  .price-tier-active {
    color: var(--success);
  }

  .text-muted {
    color: var(--text-muted);
  }

  .cart-row-controls {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .qty-stepper {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-md);
    overflow: hidden;
    background: var(--bg-surface);
  }

  .qty-btn {
    width: 30px;
    height: 30px;
    border: none;
    background: var(--bg-subtle);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--text-primary);
  }

  @media (hover: hover) and (pointer: fine) {
    .qty-btn:hover {
      background: var(--bg-hover);
    }
  }

  .qty-input {
    width: 58px;
    height: 30px;
    border: none;
    border-left: 1px solid var(--border);
    border-right: 1px solid var(--border);
    text-align: center;
    font-size: var(--text-sm);
    font-weight: 600;
    background: var(--bg-surface);
  }

  .qty-input:focus {
    outline: none;
    background: var(--accent-soft);
  }

  .cart-row-subtotal {
    flex: 1;
    text-align: right;
    font-weight: 700;
    font-size: var(--text-sm);
    white-space: nowrap;
  }

  .remove-btn {
    color: var(--text-muted);
    padding: 4px 6px;
  }

  .remove-btn:hover {
    color: var(--danger);
  }

  /* Checkout Section */
  .checkout-section {
    border-top: 1px solid var(--border);
    background: var(--bg-subtle);
    padding: var(--space-3) var(--space-4) var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .optional-fields {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-2);
  }

  .total-box {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }

  .total-label {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .total-value {
    font-size: var(--text-2xl);
    font-weight: 800;
    color: var(--text-primary);
    white-space: nowrap;
  }

  .method-group {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }

  .method-btn {
    padding: 8px 6px;
    border-radius: var(--radius-md);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-secondary);
  }

  .method-btn.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent);
  }

  .paid-label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .link-btn {
    border: none;
    background: transparent;
    padding: 0;
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--accent);
  }

  .paid-input {
    font-size: var(--text-lg);
    font-weight: 700;
    min-height: 42px;
  }

  .quick-cash-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 4px;
  }

  .quick-chip {
    padding: 4px 9px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border-strong);
    background: var(--bg-surface);
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-secondary);
  }

  @media (hover: hover) and (pointer: fine) {
    .quick-chip:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .change-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: var(--text-sm);
    font-weight: 600;
  }

  .change-label-ok,
  .change-val-ok {
    color: var(--success);
  }

  .change-val-ok,
  .change-val-short {
    font-size: var(--text-lg);
    font-weight: 800;
  }

  .change-label-short,
  .change-val-short {
    color: var(--danger);
  }

  .inline-error {
    padding: 8px 10px;
    border-radius: var(--radius-md);
    background: var(--danger-soft);
    border: 1px solid var(--danger-border);
    color: var(--danger);
    font-size: var(--text-xs);
    font-weight: 600;
  }

  .checkout-btn {
    width: 100%;
  }

  @media (max-width: 1024px) {
    .pos-layout {
      grid-template-columns: 1fr;
    }
    .cart-pane {
      position: static;
      max-height: none;
    }
  }

  @media (max-width: 520px) {
    .pos-layout {
      padding: var(--space-3);
    }
    .optional-fields {
      grid-template-columns: 1fr;
    }
  }
</style>
