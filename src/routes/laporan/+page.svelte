<script lang="ts">
  import { segmentedIndicator } from "$lib/actions/segmentedIndicator";
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { DailyReport, RangeReport, RangeReportDay } from "$lib/types";
  import {
    diffDaysInclusive,
    extractErrorMessage,
    formatDateLong,
    formatDateShort,
    formatQty,
    formatRupiah,
    formatRupiahCompact,
    monthRangeLocalISO,
    offsetLocalISO,
    parseLocalYmd,
    paymentMethodLabel,
    todayLocalISO,
  } from "$lib/utils/format";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  type ReportMode = "daily" | "range";
  type RangePreset = "today" | "7days" | "thisMonth" | "lastMonth" | "custom";

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  const SERVICE_PAGE_SIZE = 20;
  const DAILY_PAGE_SIZE = 6;
  const LOW_STOCK_PAGE_SIZE = 6;

  let mode = $state<ReportMode>("daily");
  let tabDailyEl = $state<HTMLButtonElement | null>(null);
  let tabRangeEl = $state<HTMLButtonElement | null>(null);

  // Daily mode state
  let selectedDate = $state(todayLocalISO());
  let report = $state<DailyReport | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let dailyServicePage = $state(1);
  let lowStockPage = $state(1);

  // Range mode state
  let dateFrom = $state(offsetLocalISO(-6));
  let dateTo = $state(todayLocalISO());
  let activePreset = $state<RangePreset>("7days");
  let rangeReport = $state<RangeReport | null>(null);
  let rangeLoading = $state(false);
  let rangeError = $state<string | null>(null);
  let rangeValidationError = $state<string | null>(null);
  let rangeFromInputEl = $state<HTMLInputElement | null>(null);
  let rangeLoadedOnce = $state(false);
  let hideEmptyDays = $state(false);
  let activeDayIndex = $state<number | null>(null);
  let dailyRowsPage = $state(1);
  let rangeServicePage = $state(1);

  function formatFigureCurrency(amount: number | null | undefined): {
    display: string;
    full: string;
    compact: boolean;
  } {
    const full = formatRupiah(amount);
    const safe = amount ?? 0;
    const compact = Number.isFinite(safe) && Math.abs(safe) >= 1_000_000;
    return {
      display: compact ? formatRupiahCompact(safe) : full,
      full,
      compact,
    };
  }

  const averagePerTransaction = $derived.by(() => {
    if (!report || report.transactionCount <= 0) return 0;
    return Math.round(report.revenue / report.transactionCount);
  });

  const rangeAveragePerTransaction = $derived.by(() => {
    if (!rangeReport || rangeReport.transactionCount <= 0) return 0;
    return Math.round(rangeReport.revenue / rangeReport.transactionCount);
  });

  const rangeAveragePerDay = $derived.by(() => {
    if (!rangeReport || rangeReport.byDay.length === 0) return 0;
    return Math.round(rangeReport.revenue / rangeReport.byDay.length);
  });

  const activeDaysCount = $derived.by(() => {
    if (!rangeReport) return 0;
    return rangeReport.byDay.filter((d) => d.count > 0).length;
  });

  const visibleDailyRows = $derived.by<RangeReportDay[]>(() => {
    if (!rangeReport) return [];
    if (hideEmptyDays) {
      return rangeReport.byDay.filter((d) => d.count > 0);
    }
    return rangeReport.byDay;
  });

  const dailyLowStockTotalPages = $derived(
    Math.max(1, Math.ceil((report?.lowStock.length ?? 0) / LOW_STOCK_PAGE_SIZE)),
  );
  const pagedLowStock = $derived.by(() => {
    const list = report?.lowStock ?? [];
    const safePage = Math.min(lowStockPage, dailyLowStockTotalPages);
    const start = (safePage - 1) * LOW_STOCK_PAGE_SIZE;
    return list.slice(start, start + LOW_STOCK_PAGE_SIZE);
  });

  const dailyServiceTotalPages = $derived(
    Math.max(1, Math.ceil((report?.byService.length ?? 0) / SERVICE_PAGE_SIZE)),
  );
  const pagedDailyServices = $derived.by(() => {
    const list = report?.byService ?? [];
    const safePage = Math.min(dailyServicePage, dailyServiceTotalPages);
    const start = (safePage - 1) * SERVICE_PAGE_SIZE;
    return list.slice(start, start + SERVICE_PAGE_SIZE);
  });

  const dailyRowsTotalPages = $derived(
    Math.max(1, Math.ceil(visibleDailyRows.length / DAILY_PAGE_SIZE)),
  );
  const pagedDailyRows = $derived.by(() => {
    const safePage = Math.min(dailyRowsPage, dailyRowsTotalPages);
    const start = (safePage - 1) * DAILY_PAGE_SIZE;
    return visibleDailyRows.slice(start, start + DAILY_PAGE_SIZE);
  });

  const rangeServiceTotalPages = $derived(
    Math.max(1, Math.ceil((rangeReport?.byService.length ?? 0) / SERVICE_PAGE_SIZE)),
  );
  const pagedRangeServices = $derived.by(() => {
    const list = rangeReport?.byService ?? [];
    const safePage = Math.min(rangeServicePage, rangeServiceTotalPages);
    const start = (safePage - 1) * SERVICE_PAGE_SIZE;
    return list.slice(start, start + SERVICE_PAGE_SIZE);
  });

  // Chart geometry constants (inline SVG, responsive via viewBox)
  const SVG_W = 760;
  const SVG_H = 220;
  const PLOT_LEFT = 82;
  const PLOT_RIGHT = 746;
  const PLOT_TOP = 16;
  const PLOT_BOTTOM = 182;
  const PLOT_W = PLOT_RIGHT - PLOT_LEFT;
  const PLOT_H = PLOT_BOTTOM - PLOT_TOP;

  const maxDayRevenue = $derived.by(() => {
    if (!rangeReport || rangeReport.byDay.length === 0) return 0;
    let maxVal = 0;
    for (const d of rangeReport.byDay) {
      if (d.total > maxVal) maxVal = d.total;
    }
    return maxVal;
  });

  const chartBars = $derived.by(() => {
    if (!rangeReport || rangeReport.byDay.length === 0) return [];
    const days = rangeReport.byDay;
    const count = days.length;
    const slotW = PLOT_W / count;
    const barW = Math.max(1.2, Math.min(36, slotW * 0.72));
    const maxVal = maxDayRevenue > 0 ? maxDayRevenue : 1;

    return days.map((day, idx) => {
      const ratio = day.total > 0 ? day.total / maxVal : 0;
      const barH = day.total > 0 ? Math.max(3, ratio * PLOT_H) : 0;
      const slotX = PLOT_LEFT + idx * slotW;
      const barX = slotX + (slotW - barW) / 2;
      const barY = PLOT_BOTTOM - barH;
      return {
        idx,
        day,
        slotX,
        slotW,
        barX,
        barY,
        barW,
        barH,
      };
    });
  });

  const xTickIndices = $derived.by(() => {
    const len = rangeReport?.byDay.length ?? 0;
    if (len === 0) return [];
    if (len === 1) return [0];
    if (len <= 7) return Array.from({ length: len }, (_, i) => i);
    const desired = 6;
    const indices = new Set<number>([0, len - 1]);
    for (let i = 1; i < desired - 1; i++) {
      indices.add(Math.round((i * (len - 1)) / (desired - 1)));
    }
    return Array.from(indices).sort((a, b) => a - b);
  });

  const inspectedDay = $derived.by<RangeReportDay | null>(() => {
    if (!rangeReport || rangeReport.byDay.length === 0) return null;
    if (
      activeDayIndex !== null &&
      activeDayIndex >= 0 &&
      activeDayIndex < rangeReport.byDay.length
    ) {
      return rangeReport.byDay[activeDayIndex];
    }
    return null;
  });

  const isChartScrollable = $derived(
    (rangeReport?.byDay.length ?? 0) > 14,
  );

  function formatAxisDate(ymd: string): string {
    const parsed = parseLocalYmd(ymd);
    if (!parsed) return ymd;
    return new Intl.DateTimeFormat("id-ID", {
      day: "2-digit",
      month: "short",
    }).format(parsed);
  }

  function validateRange(from: string, to: string): string | null {
    if (!from || !to) {
      return "Tanggal mulai dan tanggal akhir wajib diisi.";
    }
    if (!parseLocalYmd(from) || !parseLocalYmd(to)) {
      return "Format tanggal tidak valid. Gunakan format YYYY-MM-DD.";
    }
    const days = diffDaysInclusive(from, to);
    if (!Number.isFinite(days) || days < 1) {
      return "Tanggal mulai harus sebelum atau sama dengan tanggal akhir.";
    }
    if (days > 366) {
      return `Rentang tanggal maksimal 366 hari (saat ini dipilih ${days} hari).`;
    }
    return null;
  }

  async function loadDailyReport() {
    if (!selectedDate) return;
    loading = true;
    error = null;
    try {
      report = await api.reportDaily(selectedDate);
      dailyServicePage = 1;
      lowStockPage = 1;
    } catch (err) {
      error = extractErrorMessage(err);
    } finally {
      loading = false;
    }
  }

  function pickDailyDate(dateYmd: string) {
    selectedDate = dateYmd;
    loadDailyReport();
  }

  async function loadRangeReport(focusOnInvalid = false) {
    const validationError = validateRange(dateFrom, dateTo);
    if (validationError) {
      rangeValidationError = validationError;
      rangeLoading = false;
      if (focusOnInvalid) {
        rangeFromInputEl?.focus();
      }
      return;
    }

    rangeValidationError = null;
    rangeLoading = true;
    rangeError = null;
    activeDayIndex = null;
    try {
      rangeReport = await api.reportRange(dateFrom, dateTo);
      rangeLoadedOnce = true;
      dailyRowsPage = 1;
      rangeServicePage = 1;
    } catch (err) {
      rangeError = extractErrorMessage(err);
    } finally {
      rangeLoading = false;
    }
  }

  function applyRangePreset(preset: Exclude<RangePreset, "custom">) {
    activePreset = preset;
    const today = todayLocalISO();
    if (preset === "today") {
      dateFrom = today;
      dateTo = today;
    } else if (preset === "7days") {
      dateFrom = offsetLocalISO(-6);
      dateTo = today;
    } else if (preset === "thisMonth") {
      const m = monthRangeLocalISO(0);
      dateFrom = m.dateFrom;
      dateTo = m.dateTo;
    } else if (preset === "lastMonth") {
      const m = monthRangeLocalISO(-1);
      dateFrom = m.dateFrom;
      dateTo = m.dateTo;
    }
    loadRangeReport();
  }

  function handleCustomDateChange() {
    activePreset = "custom";
    loadRangeReport();
  }

  function switchMode(nextMode: ReportMode) {
    mode = nextMode;
    if (nextMode === "range" && !rangeLoadedOnce && !rangeLoading) {
      loadRangeReport();
    }
  }

  function handleTabKeydown(e: KeyboardEvent) {
    if (e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "Home" || e.key === "End") {
      e.preventDefault();
      let next: ReportMode;
      if (e.key === "Home") {
        next = "daily";
      } else if (e.key === "End") {
        next = "range";
      } else {
        next = mode === "daily" ? "range" : "daily";
      }
      switchMode(next);
      queueMicrotask(() => {
        if (next === "daily") tabDailyEl?.focus();
        else tabRangeEl?.focus();
      });
    }
  }

  onMount(() => {
    loadDailyReport();
  });
</script>

<svelte:head>
  <title>{storeDisplayName} — Laporan</title>
</svelte:head>

<div class="page-shell laporan-page">
  <header class="page-header">
    <div>
      <h1 class="page-title">Laporan</h1>
      <p class="page-subtitle">
        {mode === "daily"
          ? "Ringkasan omzet harian, metode pembayaran, layanan terlaris, dan stok menipis."
          : "Analisis omzet dan tren penjualan harian dalam rentang tanggal."}
      </p>
    </div>

    <div class="header-right">
      <div class="segmented-track" use:segmentedIndicator role="tablist" aria-label="Mode laporan">
        <button
          bind:this={tabDailyEl}
          id="tab-daily"
          type="button"
          role="tab"
          tabindex={mode === "daily" ? 0 : -1}
          aria-selected={mode === "daily"}
          aria-controls="panel-daily"
          class={["segmented-option", mode === "daily" && "active"]}
          onclick={() => switchMode("daily")}
          onkeydown={handleTabKeydown}
        >
          Harian
        </button>
        <button
          bind:this={tabRangeEl}
          id="tab-range"
          type="button"
          role="tab"
          tabindex={mode === "range" ? 0 : -1}
          aria-selected={mode === "range"}
          aria-controls="panel-range"
          class={["segmented-option", mode === "range" && "active"]}
          onclick={() => switchMode("range")}
          onkeydown={handleTabKeydown}
        >
          Rentang tanggal
        </button>
      </div>
    </div>
  </header>

  {#if mode === "daily"}
    <div id="panel-daily" class="tab-panel" role="tabpanel" aria-labelledby="tab-daily">
      <section class="card controls-bar" aria-label="Kontrol tanggal laporan harian">
        <div class="date-controls">
          <div class="segmented-track" use:segmentedIndicator role="radiogroup" aria-label="Pilihan tanggal cepat">
            <button
              type="button"
              role="radio"
              aria-checked={selectedDate === offsetLocalISO(-1)}
              class={["segmented-option", selectedDate === offsetLocalISO(-1) && "active"]}
              onclick={() => pickDailyDate(offsetLocalISO(-1))}
            >
              Kemarin
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={selectedDate === todayLocalISO()}
              class={["segmented-option", selectedDate === todayLocalISO() && "active"]}
              onclick={() => pickDailyDate(todayLocalISO())}
            >
              Hari ini
            </button>
          </div>
          <label class="inline-date-field">
            <span class="field-label">Tanggal</span>
            <input
              type="date"
              name="dailyDate"
              class="input well-input date-input"
              bind:value={selectedDate}
              onchange={loadDailyReport}
            />
          </label>
          <button
            type="button"
            class="btn btn-secondary tactile-btn-card"
            onclick={loadDailyReport}
            disabled={loading}
          >
            <Icon name="refresh" size={16} />
            Muat ulang
          </button>
        </div>
      </section>

      {#if error}
        <ErrorBanner message={error} onretry={loadDailyReport} />
      {:else if loading}
        <div class="kpi-grid" aria-busy="true" aria-label="Memuat ringkasan harian">
          {#each [1, 2, 3, 4] as idx (idx)}
            <div class="card kpi-card">
              <span class="skeleton-bar w-figure"></span>
              <span class="skeleton-bar w-label"></span>
            </div>
          {/each}
        </div>
        <div class="card state-box" role="status">Memuat laporan harian…</div>
      {:else if report}
        {@const revFig = formatFigureCurrency(report.revenue)}
        {@const avgFig = formatFigureCurrency(averagePerTransaction)}
        <div class="date-banner">
          Menampilkan laporan untuk <span class="date-emphasis">{formatDateLong(report.date)}</span> (transaksi batal tidak dihitung).
        </div>

        <!-- KPI Cards -->
        <section class="kpi-grid" aria-label="Ringkasan harian">
          <div class="card kpi-card">
            <div class="kpi-value tabular" title={revFig.compact ? revFig.full : undefined}>
              {revFig.display}
            </div>
            <div class="kpi-label">Total omzet</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-value tabular">{formatQty(report.transactionCount, 0)}</div>
            <div class="kpi-label">Transaksi selesai</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-value tabular" title={avgFig.compact ? avgFig.full : undefined}>
              {avgFig.display}
            </div>
            <div class="kpi-label">Rata-rata / transaksi</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-value kpi-value-row tabular">
              {#if report.lowStock.length > 0}
                <span class="kpi-warn-dot" aria-hidden="true"></span>
              {/if}
              <span>{formatQty(report.lowStock.length, 0)}</span>
            </div>
            <div class="kpi-label">Item stok menipis</div>
          </div>
        </section>

        <div class="report-grid">
          <!-- Per Metode Pembayaran -->
          <section class="card panel">
            <h2 class="panel-title">Per metode pembayaran</h2>
            {#if report.byPaymentMethod.length === 0}
              <p class="muted-note">Belum ada data metode pembayaran.</p>
            {:else}
              <div class="method-list">
                {#each report.byPaymentMethod as pm (pm.method)}
                  {@const pct = report.revenue > 0 ? Math.min(100, Math.round((pm.total / report.revenue) * 100)) : 0}
                  <div class="method-row">
                    <div class="method-top">
                      <span class="method-name">{paymentMethodLabel(pm.method)}</span>
                      <span class="method-stats tabular">
                        {pm.count} trx • <span class="method-amount">{formatRupiah(pm.total)}</span> ({pct}%)
                      </span>
                    </div>
                    <div class="bar-track" aria-hidden="true">
                      <div
                        class={["bar-fill", pct > 0 && "has-value"]}
                        style:width={`${pct}%`}
                      ></div>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </section>

          <!-- Stok Menipis -->
          <div class="section-block">
            <section class="card panel">
              <div class="panel-head">
                <h2 class="panel-title">Stok menipis saat ini</h2>
                <a href="/stok" class="btn btn-secondary tactile-btn-card">Kelola stok</a>
              </div>
              {#if report.lowStock.length === 0}
                <p class="ok-note">Semua stok bahan berada di atas batas minimum.</p>
              {:else}
                <ul class="low-list">
                  {#each pagedLowStock as stk (stk.id)}
                    <li class="low-item">
                      <span class="low-name cell-truncate" title={stk.name}>{stk.name}</span>
                      <span class="badge tactile-badge badge-warning tabular">
                        Sisa {formatQty(stk.qty)} / min {formatQty(stk.minQty)} {stk.unit}
                      </span>
                    </li>
                  {/each}
                </ul>
              {/if}
            </section>
            {#if dailyLowStockTotalPages > 1}
              {@const lowStart = (lowStockPage - 1) * LOW_STOCK_PAGE_SIZE + 1}
              {@const lowEnd = Math.min(lowStockPage * LOW_STOCK_PAGE_SIZE, report.lowStock.length)}
              <nav class="table-pager" aria-label="Navigasi stok menipis">
                <span class="pager-count tabular">Menampilkan {lowStart}–{lowEnd} dari {report.lowStock.length}</span>
                <div class="pager-actions">
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={lowStockPage <= 1}
                    onclick={() => (lowStockPage = Math.max(1, lowStockPage - 1))}
                  >
                    Sebelumnya
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={lowStockPage >= dailyLowStockTotalPages}
                    onclick={() => (lowStockPage = Math.min(dailyLowStockTotalPages, lowStockPage + 1))}
                  >
                    Berikutnya
                  </button>
                </div>
              </nav>
            {/if}
          </div>
        </div>

        <!-- Per Layanan -->
        <section class="section-block" aria-labelledby="daily-service-heading">
          <div class="section-heading-row">
            <h2 id="daily-service-heading" class="section-heading">Rincian per layanan</h2>
          </div>
          {#if report.byService.length === 0}
            <EmptyState
              title="Belum ada penjualan layanan pada tanggal ini"
              description="Transaksi yang selesai pada tanggal terpilih akan dirangkum di tabel ini."
            />
          {:else}
            <div class="table-wrap" role="region" aria-label="Rincian penjualan per layanan">
              <table class="table report-table">
                <thead>
                  <tr>
                    <th>Layanan</th>
                    <th>Qty terjual</th>
                    <th>Total omzet</th>
                  </tr>
                </thead>
                <tbody>
                  {#each pagedDailyServices as srv (srv.serviceId)}
                    <tr>
                      <td class="col-ident">
                        <span class="cell-truncate" title={srv.name}>{srv.name}</span>
                      </td>
                      <td class="tabular">{formatQty(srv.qty, 0)}</td>
                      <td class="tabular">{formatRupiah(srv.total)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            {#if dailyServiceTotalPages > 1}
              {@const srvStart = (dailyServicePage - 1) * SERVICE_PAGE_SIZE + 1}
              {@const srvEnd = Math.min(dailyServicePage * SERVICE_PAGE_SIZE, report.byService.length)}
              <nav class="table-pager" aria-label="Navigasi rincian layanan harian">
                <span class="pager-count tabular">
                  Menampilkan {srvStart}–{srvEnd} dari {report.byService.length}
                </span>
                <div class="pager-actions">
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={dailyServicePage <= 1}
                    onclick={() => (dailyServicePage = Math.max(1, dailyServicePage - 1))}
                  >
                    Sebelumnya
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={dailyServicePage >= dailyServiceTotalPages}
                    onclick={() => (dailyServicePage = Math.min(dailyServiceTotalPages, dailyServicePage + 1))}
                  >
                    Berikutnya
                  </button>
                </div>
              </nav>
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  {:else}
    <div id="panel-range" class="tab-panel" role="tabpanel" aria-labelledby="tab-range">
      <!-- Range Mode Controls -->
      <section class="card controls-bar" aria-label="Filter rentang tanggal">
        <div class="range-controls">
          <div class="segmented-track" use:segmentedIndicator role="radiogroup" aria-label="Pilihan rentang cepat">
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "today"}
              class={["segmented-option", activePreset === "today" && "active"]}
              onclick={() => applyRangePreset("today")}
            >
              Hari ini
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "7days"}
              class={["segmented-option", activePreset === "7days" && "active"]}
              onclick={() => applyRangePreset("7days")}
            >
              7 hari
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "thisMonth"}
              class={["segmented-option", activePreset === "thisMonth" && "active"]}
              onclick={() => applyRangePreset("thisMonth")}
            >
              Bulan ini
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "lastMonth"}
              class={["segmented-option", activePreset === "lastMonth" && "active"]}
              onclick={() => applyRangePreset("lastMonth")}
            >
              Bulan lalu
            </button>
          </div>

          <form
            class="custom-range-form"
            novalidate
            onsubmit={(e) => {
              e.preventDefault();
              loadRangeReport(true);
            }}
          >
            <label class="inline-date-field">
              <span class="field-label">Dari tanggal</span>
              <input
                bind:this={rangeFromInputEl}
                type="date"
                name="rangeDateFrom"
                class="input well-input date-input"
                bind:value={dateFrom}
                onchange={handleCustomDateChange}
                aria-invalid={rangeValidationError ? "true" : undefined}
                aria-describedby={rangeValidationError ? "laporan-range-error" : undefined}
              />
            </label>
            <label class="inline-date-field">
              <span class="field-label">Sampai tanggal</span>
              <input
                type="date"
                name="rangeDateTo"
                class="input well-input date-input"
                bind:value={dateTo}
                onchange={handleCustomDateChange}
                aria-invalid={rangeValidationError ? "true" : undefined}
                aria-describedby={rangeValidationError ? "laporan-range-error" : undefined}
              />
            </label>
            <button
              type="submit"
              class="btn btn-secondary tactile-btn-card"
              aria-disabled={rangeLoading ? "true" : undefined}
              onclick={(e) => {
                if (rangeLoading) e.preventDefault();
              }}
            >
              <Icon name="refresh" size={16} />
              Terapkan
            </button>
          </form>
        </div>

        {#if rangeValidationError}
          <p id="laporan-range-error" class="range-inline-error wrap-word" role="alert">
            <span>{rangeValidationError}</span>
          </p>
        {/if}
      </section>

      {#if rangeError}
        <ErrorBanner
          message={rangeError}
          onretry={() => loadRangeReport()}
        />
      {:else if rangeLoading}
        <div class="kpi-grid" aria-busy="true" aria-label="Memuat ringkasan rentang tanggal">
          {#each [1, 2, 3, 4] as idx (idx)}
            <div class="card kpi-card">
              <span class="skeleton-bar w-figure"></span>
              <span class="skeleton-bar w-label"></span>
            </div>
          {/each}
        </div>
        <div class="card state-box" role="status">Memuat laporan rentang tanggal…</div>
      {:else if rangeReport}
        {@const rangeRevFig = formatFigureCurrency(rangeReport.revenue)}
        {@const rangeAvgTrxFig = formatFigureCurrency(rangeAveragePerTransaction)}
        {@const rangeAvgDayFig = formatFigureCurrency(rangeAveragePerDay)}
        <div class="date-banner">
          Menampilkan laporan <span class="date-emphasis">{formatDateShort(rangeReport.dateFrom)}</span> –
          <span class="date-emphasis">{formatDateShort(rangeReport.dateTo)}</span>
          ({formatQty(rangeReport.byDay.length, 0)} hari • {formatQty(activeDaysCount, 0)} hari ada transaksi • transaksi batal tidak dihitung).
        </div>

        <!-- KPI Cards -->
        <section class="kpi-grid" aria-label="Ringkasan rentang tanggal">
          <div class="card kpi-card">
            <div class="kpi-value tabular" title={rangeRevFig.compact ? rangeRevFig.full : undefined}>
              {rangeRevFig.display}
            </div>
            <div class="kpi-label">Total omzet</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-value tabular">{formatQty(rangeReport.transactionCount, 0)}</div>
            <div class="kpi-label">Transaksi selesai</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-value tabular" title={rangeAvgTrxFig.compact ? rangeAvgTrxFig.full : undefined}>
              {rangeAvgTrxFig.display}
            </div>
            <div class="kpi-label">Rata-rata / transaksi</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-value tabular" title={rangeAvgDayFig.compact ? rangeAvgDayFig.full : undefined}>
              {rangeAvgDayFig.display}
            </div>
            <div class="kpi-label">Rata-rata / hari</div>
          </div>
        </section>

        <!-- Daily Chart -->
        <section class="card panel" aria-label="Grafik omzet per hari">
          <div class="panel-head">
            <div>
              <h2 class="panel-title">Grafik omzet harian</h2>
              <p class="panel-sub">
                {#if inspectedDay}
                  <span class="tabular">
                    {formatDateLong(inspectedDay.date)}:
                    <span class="method-amount">{formatRupiah(inspectedDay.total)}</span>
                    ({formatQty(inspectedDay.count, 0)} transaksi)
                  </span>
                {:else}
                  Arahkan kursor, fokus, atau pilih batang grafik untuk melihat rincian tanggal.
                {/if}
              </p>
            </div>
            <span class="badge tactile-badge badge-neutral-surface tabular">
              Puncak: {formatRupiah(maxDayRevenue)}
            </span>
          </div>

          <div
            class="chart-wrap"
            role="region"
            aria-label="Grafik omzet harian"
          >
            {#key `${rangeReport.dateFrom}:${rangeReport.dateTo}`}
              <svg
                class={["bar-chart", isChartScrollable && "wide", activeDayIndex !== null && "has-active"]}
                viewBox={`0 0 ${SVG_W} ${SVG_H}`}
                role="group"
                aria-label={`Grafik batang omzet harian dari ${rangeReport.dateFrom} sampai ${rangeReport.dateTo}`}
              >
                <!-- Horizontal Gridlines & Y-Axis Labels -->
                {#each [0, 0.5, 1] as step (step)}
                  {@const yPos = PLOT_BOTTOM - step * PLOT_H}
                  {@const val = maxDayRevenue > 0 ? Math.round(maxDayRevenue * step) : 0}
                  <line
                    x1={PLOT_LEFT}
                    y1={yPos}
                    x2={PLOT_RIGHT}
                    y2={yPos}
                    class={["grid-line", step === 0 && "axis-base"]}
                  />
                  {#if step === 0 || maxDayRevenue > 0}
                    <text x={PLOT_LEFT - 10} y={yPos + 4} text-anchor="end" class="axis-label">
                      {step === 0 ? "Rp 0" : formatRupiahCompact(val)}
                    </text>
                  {/if}
                {/each}

                <!-- Bars & Hit Targets -->
                {#each chartBars as bar (bar.day.date)}
                  {#if bar.barH > 0}
                    <rect
                      x={bar.barX}
                      y={bar.barY}
                      width={bar.barW}
                      height={bar.barH}
                      rx={bar.barW >= 6 ? 3 : 1}
                      class={["chart-bar", activeDayIndex === bar.idx && "active"]}
                    />
                  {/if}
                  <rect
                    x={bar.slotX}
                    y={PLOT_TOP}
                    width={bar.slotW}
                    height={PLOT_H}
                    fill="transparent"
                    class="hit-target"
                    role="button"
                    tabindex="0"
                    aria-pressed={activeDayIndex === bar.idx}
                    aria-label={`${formatDateShort(bar.day.date)}: ${bar.day.count} transaksi, ${formatRupiah(bar.day.total)}`}
                    onmouseenter={() => (activeDayIndex = bar.idx)}
                    onmouseleave={() => {
                      if (activeDayIndex === bar.idx) activeDayIndex = null;
                    }}
                    onfocus={() => (activeDayIndex = bar.idx)}
                    onblur={() => {
                      if (activeDayIndex === bar.idx) activeDayIndex = null;
                    }}
                    onclick={() => (activeDayIndex = bar.idx)}
                    onkeydown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        activeDayIndex = bar.idx;
                      }
                    }}
                  />
                {/each}

                <!-- X-Axis Labels -->
                {#each xTickIndices as tickIdx (tickIdx)}
                  {@const bar = chartBars[tickIdx]}
                  {#if bar}
                    {@const centerX = bar.slotX + bar.slotW / 2}
                    {@const anchor =
                      tickIdx === 0 && xTickIndices.length > 1
                        ? "start"
                        : tickIdx === chartBars.length - 1 && xTickIndices.length > 1
                          ? "end"
                          : "middle"}
                    <text x={centerX} y={PLOT_BOTTOM + 20} text-anchor={anchor} class="axis-label">
                      {formatAxisDate(bar.day.date)}
                    </text>
                  {/if}
                {/each}
              </svg>
            {/key}
          </div>
          {#if isChartScrollable}
            <p class="scroll-hint">Geser grafik ke samping untuk melihat seluruh rentang hari.</p>
          {/if}
        </section>

        <div class="report-grid">
          <!-- Per Metode Pembayaran -->
          <section class="card panel">
            <h2 class="panel-title">Per metode pembayaran</h2>
            {#if rangeReport.byPaymentMethod.length === 0}
              <p class="muted-note">Belum ada data metode pembayaran.</p>
            {:else}
              <div class="method-list">
                {#each rangeReport.byPaymentMethod as pm (pm.method)}
                  {@const pct =
                    rangeReport.revenue > 0
                      ? Math.min(100, Math.round((pm.total / rangeReport.revenue) * 100))
                      : 0}
                  <div class="method-row">
                    <div class="method-top">
                      <span class="method-name">{paymentMethodLabel(pm.method)}</span>
                      <span class="method-stats tabular">
                        {pm.count} trx • <span class="method-amount">{formatRupiah(pm.total)}</span> ({pct}%)
                      </span>
                    </div>
                    <div class="bar-track" aria-hidden="true">
                      <div
                        class={["bar-fill", pct > 0 && "has-value"]}
                        style:width={`${pct}%`}
                      ></div>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </section>

          <!-- Daftar Per Hari -->
          <section class="section-block" aria-labelledby="range-daily-heading">
            <div class="section-heading-row">
              <h2 id="range-daily-heading" class="section-heading">
                Rincian per hari ({formatQty(visibleDailyRows.length, 0)})
              </h2>
              <label class="checkbox-inline">
                <input
                  type="checkbox"
                  class="checkbox-control"
                  bind:checked={hideEmptyDays}
                  onchange={() => (dailyRowsPage = 1)}
                />
                <span>Sembunyikan hari kosong</span>
              </label>
            </div>

            {#if visibleDailyRows.length === 0}
              <div class="card panel">
                <p class="muted-note">Tidak ada hari dengan transaksi pada rentang ini.</p>
              </div>
            {:else}
              <div class="table-wrap" role="region" aria-label="Rincian omzet per hari">
                <table class="table report-table">
                  <thead>
                    <tr>
                      <th>Tanggal</th>
                      <th>Transaksi</th>
                      <th>Omzet</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each pagedDailyRows as d (d.date)}
                      <tr class={[d.count === 0 && "zero-day"]}>
                        <td class="col-ident tabular nowrap-cell">{formatDateShort(d.date)}</td>
                        <td class="tabular">{formatQty(d.count, 0)}</td>
                        <td class={["tabular", d.total === 0 && "muted-zero"]}>
                          {formatRupiah(d.total)}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
              {#if dailyRowsTotalPages > 1}
                {@const dStart = (dailyRowsPage - 1) * DAILY_PAGE_SIZE + 1}
                {@const dEnd = Math.min(dailyRowsPage * DAILY_PAGE_SIZE, visibleDailyRows.length)}
                <nav class="table-pager" aria-label="Navigasi rincian per hari">
                  <span class="pager-count tabular">
                    Menampilkan {dStart}–{dEnd} dari {visibleDailyRows.length}
                  </span>
                  <div class="pager-actions">
                    <button
                      type="button"
                      class="btn btn-secondary tactile-btn"
                      disabled={dailyRowsPage <= 1}
                      onclick={() => (dailyRowsPage = Math.max(1, dailyRowsPage - 1))}
                    >
                      Sebelumnya
                    </button>
                    <button
                      type="button"
                      class="btn btn-secondary tactile-btn"
                      disabled={dailyRowsPage >= dailyRowsTotalPages}
                      onclick={() => (dailyRowsPage = Math.min(dailyRowsTotalPages, dailyRowsPage + 1))}
                    >
                      Berikutnya
                    </button>
                  </div>
                </nav>
              {/if}
            {/if}
          </section>
        </div>

        <!-- Per Layanan -->
        <section class="section-block" aria-labelledby="range-service-heading">
          <div class="section-heading-row">
            <h2 id="range-service-heading" class="section-heading">Rincian per layanan</h2>
          </div>
          {#if rangeReport.byService.length === 0}
            <EmptyState
              title="Belum ada penjualan layanan pada rentang tanggal ini"
              description="Transaksi yang selesai dalam rentang terpilih akan dirangkum di tabel ini."
            />
          {:else}
            <div class="table-wrap" role="region" aria-label="Rincian penjualan per layanan">
              <table class="table report-table">
                <thead>
                  <tr>
                    <th>Layanan</th>
                    <th>Qty terjual</th>
                    <th>Total omzet</th>
                  </tr>
                </thead>
                <tbody>
                  {#each pagedRangeServices as srv (srv.serviceId)}
                    <tr>
                      <td class="col-ident">
                        <span class="cell-truncate" title={srv.name}>{srv.name}</span>
                      </td>
                      <td class="tabular">{formatQty(srv.qty, 0)}</td>
                      <td class="tabular">{formatRupiah(srv.total)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            {#if rangeServiceTotalPages > 1}
              {@const rsStart = (rangeServicePage - 1) * SERVICE_PAGE_SIZE + 1}
              {@const rsEnd = Math.min(rangeServicePage * SERVICE_PAGE_SIZE, rangeReport.byService.length)}
              <nav class="table-pager" aria-label="Navigasi rincian layanan rentang">
                <span class="pager-count tabular">
                  Menampilkan {rsStart}–{rsEnd} dari {rangeReport.byService.length}
                </span>
                <div class="pager-actions">
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={rangeServicePage <= 1}
                    onclick={() => (rangeServicePage = Math.max(1, rangeServicePage - 1))}
                  >
                    Sebelumnya
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={rangeServicePage >= rangeServiceTotalPages}
                    onclick={() => (rangeServicePage = Math.min(rangeServiceTotalPages, rangeServicePage + 1))}
                  >
                    Berikutnya
                  </button>
                </div>
              </nav>
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  {/if}
</div>

<style>
  .laporan-page {
    --laporan-hairline: 0.5px;
    --laporan-line: var(--border);
    --laporan-well: var(--bg-app);
    --laporan-well-focus: var(--bg-hover);
    --laporan-focus-ring: var(--focus-ring, var(--text-muted));
    --laporan-control-h: 36px;
    --laporan-row-h: 38px;
    --laporan-text-field: var(--text-sm);
    --laporan-btn-page-bg: var(--bg-surface);
    --laporan-btn-page-hover: var(--bg-subtle);
    --laporan-btn-card-bg: var(--bg-surface);
    --laporan-btn-card-hover: var(--bg-subtle);
    --laporan-shadow-button:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --laporan-shadow-toggle: var(--laporan-shadow-button);
    --laporan-shadow-card:
      0 0 0 1px color-mix(in srgb, var(--text-primary) 7%, transparent),
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 3px 4px -2px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --laporan-shadow-table:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent);
    --laporan-shadow-badge:
      0 1px 2px 0 color-mix(in srgb, currentColor 16%, transparent),
      0 0 0 1px color-mix(in srgb, currentColor 14%, transparent);

    max-width: 1200px;
    gap: var(--space-6);
    padding: var(--space-6) var(--space-5) var(--space-8);
  }

  :global(:root[data-theme="gelap"]) .laporan-page,
  :global(:root[data-theme="malam"]) .laporan-page {
    --laporan-well: var(--bg-subtle);
    --laporan-well-focus: var(--bg-hover);
    --laporan-btn-page-bg: var(--bg-subtle);
    --laporan-btn-page-hover: var(--bg-hover);
    --laporan-btn-card-bg: var(--bg-hover);
    --laporan-btn-card-hover: var(--bg-active);
    --laporan-shadow-button:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm);
    --laporan-shadow-toggle: var(--laporan-shadow-button);
    --laporan-shadow-card:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm),
      0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
    --laporan-shadow-table: var(--shadow-sm);
    --laporan-shadow-badge:
      0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
      var(--shadow-sm);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .laporan-page {
      --laporan-well: var(--bg-subtle);
      --laporan-well-focus: var(--bg-hover);
      --laporan-btn-page-bg: var(--bg-subtle);
      --laporan-btn-page-hover: var(--bg-hover);
      --laporan-btn-card-bg: var(--bg-hover);
      --laporan-btn-card-hover: var(--bg-active);
      --laporan-shadow-button:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm);
      --laporan-shadow-toggle: var(--laporan-shadow-button);
      --laporan-shadow-card:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm),
        0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
      --laporan-shadow-table: var(--shadow-sm);
      --laporan-shadow-badge:
        0 0 0 0.5px color-mix(in srgb, currentColor 34%, var(--bg-app)),
        var(--shadow-sm);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .laporan-page {
      --laporan-control-h: 44px;
      --laporan-row-h: 44px;
      padding: var(--space-5);
      gap: var(--space-4);
    }
  }

  @media (pointer: coarse), screen and (max-width: 47.99rem) {
    .laporan-page {
      --laporan-text-field: 16px;
    }
  }

  @keyframes laporan-enter {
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
    .laporan-page {
      animation: laporan-enter 240ms var(--ease-out);
    }
  }

  .laporan-page .page-title {
    font-size: var(--text-xl);
    line-height: 28px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
  }

  .laporan-page .page-subtitle {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-top: 4px;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .segmented-track {
    display: inline-grid;
    grid-auto-flow: column;
    grid-auto-columns: 1fr;
    align-items: center;
    height: var(--laporan-control-h);
    padding: 4px;
    gap: 4px;
    border-radius: var(--radius-full);
    background: var(--laporan-well);
    max-width: 100%;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .segmented-track::-webkit-scrollbar {
    display: none;
  }

  .segmented-option {
    height: calc(var(--laporan-control-h) - 8px);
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
    --seg-indicator-bg: var(--laporan-btn-card-bg);
    --seg-indicator-shadow: var(--laporan-shadow-toggle);
  }

  .segmented-option.active {
    color: var(--text-primary);
  }

  .segmented-option:active {
    transform: scale(0.97);
  }

  .segmented-option:focus-visible {
    outline: 2px solid var(--laporan-focus-ring);
    outline-offset: 2px;
  }

  .tactile-btn,
  .tactile-btn-card {
    min-height: var(--laporan-control-h);
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    letter-spacing: -0.01em;
    box-shadow: var(--laporan-shadow-button);
    transition:
      background-color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .tactile-btn {
    background: var(--laporan-btn-page-bg);
    color: var(--text-primary);
  }

  .tactile-btn-card {
    background: var(--laporan-btn-card-bg);
    color: var(--text-primary);
  }

  @media (hover: hover) and (pointer: fine) {
    .tactile-btn:hover:not(:disabled) {
      background: var(--laporan-btn-page-hover);
    }

    .tactile-btn-card:hover:not(:disabled) {
      background: var(--laporan-btn-card-hover);
    }
  }

  .tactile-btn:active:not(:disabled),
  .tactile-btn-card:active:not(:disabled) {
    transform: scale(0.97);
  }

  .tactile-btn:focus-visible,
  .tactile-btn-card:focus-visible {
    outline: 2px solid var(--laporan-focus-ring);
    outline-offset: 2px;
  }

  .tab-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    min-width: 0;
  }

  .laporan-page .card {
    border: none;
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--laporan-shadow-card);
  }

  .controls-bar {
    padding: var(--space-3) var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .date-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }

  .range-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .custom-range-form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
  }

  .inline-date-field {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
  }

  .inline-date-field .field-label {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .well-input {
    min-height: var(--laporan-control-h);
    height: var(--laporan-control-h);
    padding: 0 var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: var(--laporan-well);
    color: var(--text-primary);
    font-size: var(--laporan-text-field);
    line-height: 20px;
    font-weight: 500;
    transition:
      background-color 150ms var(--ease-out),
      box-shadow 150ms var(--ease-out);
  }

  .well-input:focus {
    background: var(--laporan-well-focus);
    outline: none;
    box-shadow: 0 0 0 2px var(--laporan-focus-ring);
  }

  .well-input[aria-invalid="true"] {
    box-shadow: 0 0 0 1px var(--danger);
  }

  .well-input[aria-invalid="true"]:focus {
    box-shadow: 0 0 0 2px var(--laporan-focus-ring);
  }

  .date-input {
    width: auto;
    max-width: 100%;
  }

  .range-inline-error {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--text-xs);
    line-height: 16px;
    font-weight: 500;
    color: var(--danger);
  }

  .wrap-word {
    overflow-wrap: break-word;
    word-break: normal;
  }

  .nowrap-cell {
    white-space: nowrap;
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .date-banner {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-secondary);
  }

  .date-emphasis {
    color: var(--text-primary);
  }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .kpi-card {
    padding: var(--space-4) var(--space-5);
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .kpi-value {
    font-size: var(--text-2xl);
    line-height: 32px;
    font-weight: 500;
    letter-spacing: -0.02em;
    color: var(--text-primary);
  }

  .kpi-value-row {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .kpi-warn-dot {
    width: 8px;
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--warning);
    flex-shrink: 0;
  }

  .kpi-label {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .skeleton-bar {
    display: inline-block;
    border-radius: var(--radius-sm);
    background: var(--laporan-well);
  }

  .skeleton-bar.w-figure {
    width: 112px;
    height: 24px;
    margin: 4px 0;
  }

  .skeleton-bar.w-label {
    width: 88px;
    height: 14px;
    margin: 3px 0;
  }

  @media (prefers-reduced-motion: no-preference) {
    .skeleton-bar {
      animation: laporan-pulse 1.2s ease-in-out infinite alternate;
    }
  }

  @keyframes laporan-pulse {
    from { opacity: 0.55; }
    to { opacity: 1; }
  }

  .report-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
    align-items: start;
  }

  .panel {
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .panel-title {
    font-size: var(--text-base);
    line-height: 24px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .panel-sub {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-secondary);
    margin-top: 2px;
    min-height: 20px;
  }

  .section-block {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .section-heading-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
  }

  .section-heading {
    font-size: var(--text-base);
    line-height: 24px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .tactile-badge {
    height: 20px;
    padding: 0 8px;
    border: none;
    border-radius: var(--radius-full);
    font-size: var(--text-xs);
    line-height: 20px;
    font-weight: 500;
    box-shadow: var(--laporan-shadow-badge);
  }

  .badge-neutral-surface {
    background: var(--laporan-btn-card-bg);
    color: var(--text-secondary);
    box-shadow: var(--laporan-shadow-button);
  }

  .chart-wrap {
    width: 100%;
    overflow-x: auto;
    overscroll-behavior-x: contain;
  }

  .bar-chart {
    width: 100%;
    min-width: 0;
    height: auto;
    display: block;
  }

  .bar-chart.wide {
    min-width: 560px;
  }

  .scroll-hint {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-muted);
  }

  .grid-line {
    stroke: var(--border);
    stroke-width: 0.5;
  }

  .grid-line.axis-base {
    stroke: var(--border-strong);
    stroke-width: 0.5;
  }

  .axis-label {
    fill: var(--text-muted);
    font-size: var(--text-xs);
    font-variant-numeric: tabular-nums;
  }

  @keyframes chart-bar-fade {
    from { opacity: 0; }
    to { opacity: 0.88; }
  }

  .chart-bar {
    fill: var(--accent-solid);
    opacity: 0.88;
    transition: opacity 150ms var(--ease-out), fill 150ms var(--ease-out);
  }

  @media (prefers-reduced-motion: no-preference) {
    .chart-bar {
      animation: chart-bar-fade 80ms var(--ease-out);
    }
  }

  .bar-chart.has-active .chart-bar:not(.active) {
    opacity: 0.35;
  }

  .chart-bar.active {
    opacity: 1;
    fill: var(--accent-solid-hover);
  }

  .hit-target {
    cursor: pointer;
  }

  .hit-target:focus-visible {
    outline: none;
    stroke: var(--laporan-focus-ring);
    stroke-width: 1.5;
    fill: var(--accent-soft);
  }

  .laporan-page .table-wrap {
    border: var(--laporan-hairline) solid var(--laporan-line);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--laporan-shadow-table);
  }

  .report-table th {
    height: var(--laporan-row-h);
    padding: 9px 14px;
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    text-align: left;
    border-bottom: var(--laporan-hairline) solid var(--laporan-line);
  }

  .report-table td {
    height: var(--laporan-row-h);
    padding: 9px 14px;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    text-align: left;
    vertical-align: middle;
    border-bottom: var(--laporan-hairline) solid var(--laporan-line);
  }

  .report-table td.col-ident {
    color: var(--text-primary);
  }

  .report-table th + th,
  .report-table td + td {
    border-left: var(--laporan-hairline) solid var(--laporan-line);
  }

  .report-table tbody tr:last-child td {
    border-bottom: none;
  }

  .cell-truncate {
    display: inline-block;
    max-width: 32ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: bottom;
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

  .checkbox-inline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 28px;
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    user-select: none;
  }

  .checkbox-control {
    width: 16px;
    height: 16px;
    margin: 0;
    flex-shrink: 0;
  }

  .zero-day td {
    color: var(--text-muted);
  }

  .muted-zero {
    color: var(--text-muted);
  }

  .method-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .method-row {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .method-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .method-name {
    font-weight: 500;
    color: var(--text-primary);
  }

  .method-stats {
    color: var(--text-secondary);
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .method-amount {
    color: var(--text-primary);
  }

  .bar-track {
    height: 10px;
    border-radius: var(--radius-full);
    background: var(--laporan-well);
    overflow: hidden;
  }

  .bar-fill {
    height: 100%;
    background: var(--accent-solid);
    border-radius: var(--radius-full);
  }

  .bar-fill.has-value {
    min-width: 2%;
  }

  .low-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .low-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 9px 0;
    border-bottom: var(--laporan-hairline) solid var(--laporan-line);
  }

  .low-item:last-child {
    border-bottom: none;
  }

  .low-name {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-primary);
    min-width: 0;
  }

  .ok-note {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--success);
  }

  .muted-note {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-muted);
  }

  @media (max-width: 960px) {
    .kpi-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .report-grid {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 600px) {
    .header-right,
    .header-right .segmented-track {
      width: 100%;
    }

    .header-right .segmented-option {
      flex: 1;
      text-align: center;
    }

    .panel-head .tactile-btn-card {
      width: 100%;
    }

    .kpi-grid {
      grid-template-columns: 1fr;
    }

    .panel {
      padding: var(--space-4);
    }

    .report-table th,
    .report-table td {
      padding: 8px 10px;
    }

    .cell-truncate {
      max-width: 16ch;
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
