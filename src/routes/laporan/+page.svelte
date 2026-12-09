<script lang="ts">
  import { segmentedIndicator } from "$lib/actions/segmentedIndicator";
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type {
    DailyReport,
    RangeReport,
    RangeReportDay,
    Service,
    ServiceCategory,
    Transaction,
  } from "$lib/types";
  import {
    categoryLabel,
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
    toLocalDateISO,
  } from "$lib/utils/format";
  import {
    averageBasket,
    byCategory,
    cancelStats,
    delta,
    fillDays,
    hourWeekdayMatrix,
    movingAverage,
    previousRange,
    topNWithOthers,
  } from "$lib/reports";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";
  import BarList from "$lib/components/charts/BarList.svelte";
  import ChartCard from "$lib/components/charts/ChartCard.svelte";
  import DonutChart from "$lib/components/charts/DonutChart.svelte";
  import Heatmap from "$lib/components/charts/Heatmap.svelte";
  import StatTile from "$lib/components/charts/StatTile.svelte";
  import TrendChart from "$lib/components/charts/TrendChart.svelte";

  type ReportMode = "daily" | "range";
  type RangePreset = "today" | "7days" | "thisMonth" | "lastMonth" | "custom";
  type ServiceMetric = "total" | "qty";
  type TrendComparisonMode = "previous" | "ma7";

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  const SERVICE_PAGE_SIZE = 20;
  const DAILY_PAGE_SIZE = 6;
  const LOW_STOCK_PAGE_SIZE = 6;
  const TX_FETCH_LIMIT = 5000;

  let mode = $state<ReportMode>("daily");
  let tabDailyEl = $state<HTMLButtonElement | null>(null);
  let tabRangeEl = $state<HTMLButtonElement | null>(null);

  // Shared services catalog for category aggregation
  let services = $state<Service[]>([]);
  let servicesError = $state<string | null>(null);

  // Daily mode state
  let selectedDate = $state(todayLocalISO());
  let report = $state<DailyReport | null>(null);
  let prevDailyReport = $state<DailyReport | null>(null);
  let dailyTxs = $state<Transaction[]>([]);
  let prevDailyTxs = $state<Transaction[]>([]);
  let dailyAuxLoaded = $state(false);
  let dailyAuxError = $state<string | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let dailyServicePage = $state(1);
  let lowStockPage = $state(1);
  let dailyServiceMetric = $state<ServiceMetric>("total");
  let dailyLoadSeq = 0;

  // Range mode state
  let dateFrom = $state(offsetLocalISO(-6));
  let dateTo = $state(todayLocalISO());
  let activePreset = $state<RangePreset>("7days");
  let rangeReport = $state<RangeReport | null>(null);
  let prevRangeReport = $state<RangeReport | null>(null);
  let rangeTxs = $state<Transaction[]>([]);
  let prevRangeTxs = $state<Transaction[]>([]);
  let rangeTxLoaded = $state(false);
  let rangeTxError = $state<string | null>(null);
  let rangeLoading = $state(false);
  let rangeError = $state<string | null>(null);
  let rangeValidationError = $state<string | null>(null);
  let rangeFromInputEl = $state<HTMLInputElement | null>(null);
  let rangeLoadedOnce = $state(false);
  let hideEmptyDays = $state(false);
  let dailyRowsPage = $state(1);
  let rangeServicePage = $state(1);
  let rangeServiceMetric = $state<ServiceMetric>("total");
  let trendComparisonMode = $state<TrendComparisonMode>("previous");
  let rangeLoadSeq = 0;

  function formatTileCurrency(amount: number | null | undefined): string {
    const safe = amount ?? 0;
    if (Number.isFinite(safe) && Math.abs(safe) >= 100_000_000) {
      return formatRupiahCompact(safe);
    }
    return formatRupiah(safe);
  }

  function formatCategoryName(raw: string): string {
    const mapped = categoryLabel(raw as ServiceCategory);
    if (mapped !== raw) return mapped;
    return raw ? raw.charAt(0).toUpperCase() + raw.slice(1) : "Lainnya";
  }

  function buildPaymentRows(
    items: { method: DailyReport["byPaymentMethod"][number]["method"]; count: number; total: number }[],
  ) {
    return items
      .filter((pm) => pm.total > 0)
      .toSorted((a, b) => b.total - a.total)
      .map((pm) => ({
        label: paymentMethodLabel(pm.method),
        value: pm.total,
      }));
  }

  function buildTopServiceRows(
    items: { serviceId: string; name: string; qty: number; total: number }[],
    metric: ServiceMetric,
  ) {
    const mapped = items
      .map((item) => ({
        label: item.name,
        value: metric === "qty" ? item.qty : item.total,
      }))
      .filter((row) => Number.isFinite(row.value) && row.value > 0);
    return topNWithOthers(mapped, 5);
  }

  function buildCategoryRows(
    items: { serviceId: string; qty: number; total: number }[],
    catalog: Service[],
  ) {
    return byCategory(items, catalog)
      .filter((row) => row.total > 0)
      .map((row) => ({
        label: formatCategoryName(row.category),
        value: row.total,
      }));
  }

  function dailyCancelSparkline(
    days: RangeReportDay[],
    txs: Transaction[],
  ): number[] {
    if (days.length <= 1) return [];
    const byDate = new Map<string, { total: number; cancelled: number }>();
    for (const tx of txs) {
      if (tx.deletedAt) continue;
      const ymd = toLocalDateISO(tx.createdAt);
      if (!ymd) continue;
      const bucket = byDate.get(ymd) ?? { total: 0, cancelled: 0 };
      bucket.total += 1;
      if (tx.status === "batal") bucket.cancelled += 1;
      byDate.set(ymd, bucket);
    }
    return days.map((day) => {
      const bucket = byDate.get(day.date);
      if (!bucket || bucket.total <= 0) return 0;
      return Math.round((bucket.cancelled / bucket.total) * 1000) / 10;
    });
  }

  // Daily derived values
  const dailyBasket = $derived(
    report ? averageBasket(report.revenue, report.transactionCount) : 0,
  );
  const prevDailyBasket = $derived(
    prevDailyReport
      ? averageBasket(prevDailyReport.revenue, prevDailyReport.transactionCount)
      : 0,
  );
  const dailyCancel = $derived(cancelStats(dailyTxs));
  const prevDailyCancel = $derived(cancelStats(prevDailyTxs));

  const dailyRevenueDelta = $derived(
    report && prevDailyReport
      ? delta(report.revenue, prevDailyReport.revenue).pct
      : null,
  );
  const dailyTxDelta = $derived(
    report && prevDailyReport
      ? delta(report.transactionCount, prevDailyReport.transactionCount).pct
      : null,
  );
  const dailyBasketDelta = $derived(
    report && prevDailyReport ? delta(dailyBasket, prevDailyBasket).pct : null,
  );
  const dailyCancelDelta = $derived(
    dailyAuxLoaded ? delta(dailyCancel.rate, prevDailyCancel.rate).pct : null,
  );

  const dailyPaymentRows = $derived(
    report ? buildPaymentRows(report.byPaymentMethod) : [],
  );
  const dailyTopServices = $derived(
    report ? buildTopServiceRows(report.byService, dailyServiceMetric) : [],
  );
  const dailyCategoryRows = $derived(
    report ? buildCategoryRows(report.byService, services) : [],
  );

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

  // Range derived values
  const filledCurrentDays = $derived.by<RangeReportDay[]>(() => {
    if (!rangeReport) return [];
    return fillDays(rangeReport.byDay, rangeReport.dateFrom, rangeReport.dateTo);
  });

  const filledPrevDays = $derived.by<RangeReportDay[]>(() => {
    if (!prevRangeReport) return [];
    return fillDays(
      prevRangeReport.byDay,
      prevRangeReport.dateFrom,
      prevRangeReport.dateTo,
    );
  });

  const rangeBasket = $derived(
    rangeReport
      ? averageBasket(rangeReport.revenue, rangeReport.transactionCount)
      : 0,
  );
  const prevRangeBasket = $derived(
    prevRangeReport
      ? averageBasket(
          prevRangeReport.revenue,
          prevRangeReport.transactionCount,
        )
      : 0,
  );
  const rangeCancel = $derived(cancelStats(rangeTxs));
  const prevRangeCancel = $derived(cancelStats(prevRangeTxs));

  const rangeRevenueDelta = $derived(
    rangeReport && prevRangeReport
      ? delta(rangeReport.revenue, prevRangeReport.revenue).pct
      : null,
  );
  const rangeTxDelta = $derived(
    rangeReport && prevRangeReport
      ? delta(rangeReport.transactionCount, prevRangeReport.transactionCount)
          .pct
      : null,
  );
  const rangeBasketDelta = $derived(
    rangeReport && prevRangeReport
      ? delta(rangeBasket, prevRangeBasket).pct
      : null,
  );
  const rangeCancelDelta = $derived(
    rangeTxLoaded ? delta(rangeCancel.rate, prevRangeCancel.rate).pct : null,
  );

  const canShowMovingAverage = $derived(filledCurrentDays.length >= 14);
  const effectiveTrendMode = $derived<TrendComparisonMode>(
    canShowMovingAverage ? trendComparisonMode : "previous",
  );

  const revenueMovingAverage = $derived(
    movingAverage(
      filledCurrentDays.map((d) => d.total),
      7,
    ),
  );

  const trendPoints = $derived.by(() => {
    return filledCurrentDays.map((day, idx) => ({
      label: formatDateShort(day.date),
      value: day.total,
      comparison:
        effectiveTrendMode === "ma7"
          ? (revenueMovingAverage[idx] ?? null)
          : (filledPrevDays[idx]?.total ?? null),
    }));
  });

  const trendComparisonLabel = $derived.by(() => {
    if (effectiveTrendMode === "ma7") {
      return "Rata-rata 7 hari";
    }
    if (prevRangeReport) {
      return `Periode lalu (${formatDateShort(prevRangeReport.dateFrom)} - ${formatDateShort(prevRangeReport.dateTo)})`;
    }
    return "Periode sebelumnya";
  });

  const rangeAveragePerDay = $derived(
    rangeReport
      ? averageBasket(rangeReport.revenue, filledCurrentDays.length)
      : 0,
  );

  const activeDaysCount = $derived(
    filledCurrentDays.filter((d) => d.count > 0).length,
  );

  const rangePaymentRows = $derived(
    rangeReport ? buildPaymentRows(rangeReport.byPaymentMethod) : [],
  );
  const rangeTopServices = $derived(
    rangeReport
      ? buildTopServiceRows(rangeReport.byService, rangeServiceMetric)
      : [],
  );
  const rangeCategoryRows = $derived(
    rangeReport ? buildCategoryRows(rangeReport.byService, services) : [],
  );
  const heatmapMatrix = $derived(hourWeekdayMatrix(rangeTxs));
  const heatmapTotalCount = $derived(
    heatmapMatrix.reduce(
      (sum, row) => sum + row.reduce((rowSum, val) => rowSum + val, 0),
      0,
    ),
  );
  const rangeCancelSpark = $derived(
    rangeTxLoaded ? dailyCancelSparkline(filledCurrentDays, rangeTxs) : [],
  );

  const visibleDailyRows = $derived.by<RangeReportDay[]>(() => {
    if (hideEmptyDays) {
      return filledCurrentDays.filter((d) => d.count > 0);
    }
    return filledCurrentDays;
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
    Math.max(
      1,
      Math.ceil((rangeReport?.byService.length ?? 0) / SERVICE_PAGE_SIZE),
    ),
  );
  const pagedRangeServices = $derived.by(() => {
    const list = rangeReport?.byService ?? [];
    const safePage = Math.min(rangeServicePage, rangeServiceTotalPages);
    const start = (safePage - 1) * SERVICE_PAGE_SIZE;
    return list.slice(start, start + SERVICE_PAGE_SIZE);
  });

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

  async function ensureServicesLoaded() {
    try {
      const list = await api.servicesList(true);
      services = list;
      servicesError = null;
    } catch (err) {
      servicesError = extractErrorMessage(err);
    }
  }

  async function loadDailyReport() {
    if (!selectedDate) return;
    const seq = ++dailyLoadSeq;
    loading = true;
    error = null;
    dailyAuxError = null;
    dailyAuxLoaded = false;

    const prev = previousRange(selectedDate, selectedDate);

    try {
      const [dailyRes, prevRes, currTxRes, prevTxRes] =
        await Promise.allSettled([
          api.reportDaily(selectedDate),
          prev.from ? api.reportDaily(prev.from) : Promise.resolve(null),
          api.transactionsList({
            dateFrom: selectedDate,
            dateTo: selectedDate,
            limit: TX_FETCH_LIMIT,
          }),
          prev.from
            ? api.transactionsList({
                dateFrom: prev.from,
                dateTo: prev.to,
                limit: TX_FETCH_LIMIT,
              })
            : Promise.resolve([]),
          ensureServicesLoaded(),
        ]);

      if (seq !== dailyLoadSeq) return;

      if (dailyRes.status === "rejected") {
        error = extractErrorMessage(dailyRes.reason);
        return;
      }

      report = dailyRes.value;
      prevDailyReport = prevRes.status === "fulfilled" ? prevRes.value : null;

      if (currTxRes.status === "fulfilled") {
        dailyTxs = currTxRes.value;
        prevDailyTxs =
          prevTxRes.status === "fulfilled" ? prevTxRes.value : [];
        dailyAuxLoaded = true;
      } else {
        dailyTxs = [];
        prevDailyTxs = [];
        dailyAuxError = extractErrorMessage(currTxRes.reason);
      }

      dailyServicePage = 1;
      lowStockPage = 1;
    } catch (err) {
      if (seq !== dailyLoadSeq) return;
      error = extractErrorMessage(err);
    } finally {
      if (seq === dailyLoadSeq) {
        loading = false;
      }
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

    const seq = ++rangeLoadSeq;
    rangeValidationError = null;
    rangeLoading = true;
    rangeError = null;
    rangeTxError = null;
    rangeTxLoaded = false;

    const prev = previousRange(dateFrom, dateTo);

    try {
      const [rangeRes, prevRes, currTxRes, prevTxRes] =
        await Promise.allSettled([
          api.reportRange(dateFrom, dateTo),
          prev.from && prev.to
            ? api.reportRange(prev.from, prev.to)
            : Promise.resolve(null),
          api.transactionsList({
            dateFrom,
            dateTo,
            limit: TX_FETCH_LIMIT,
          }),
          prev.from && prev.to
            ? api.transactionsList({
                dateFrom: prev.from,
                dateTo: prev.to,
                limit: TX_FETCH_LIMIT,
              })
            : Promise.resolve([]),
          ensureServicesLoaded(),
        ]);

      if (seq !== rangeLoadSeq) return;

      if (rangeRes.status === "rejected") {
        rangeError = extractErrorMessage(rangeRes.reason);
        return;
      }

      rangeReport = rangeRes.value;
      prevRangeReport = prevRes.status === "fulfilled" ? prevRes.value : null;

      if (currTxRes.status === "fulfilled") {
        rangeTxs = currTxRes.value;
        prevRangeTxs =
          prevTxRes.status === "fulfilled" ? prevTxRes.value : [];
        rangeTxLoaded = true;
      } else {
        rangeTxs = [];
        prevRangeTxs = [];
        rangeTxError = extractErrorMessage(currTxRes.reason);
      }

      rangeLoadedOnce = true;
      dailyRowsPage = 1;
      rangeServicePage = 1;
    } catch (err) {
      if (seq !== rangeLoadSeq) return;
      rangeError = extractErrorMessage(err);
    } finally {
      if (seq === rangeLoadSeq) {
        rangeLoading = false;
      }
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
    if (
      e.key === "ArrowLeft" ||
      e.key === "ArrowRight" ||
      e.key === "Home" ||
      e.key === "End"
    ) {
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
  <title>{storeDisplayName} - Laporan</title>
</svelte:head>

<div class="page-shell laporan-page">
  <header class="page-header">
    <div>
      <h1 class="page-title">Laporan</h1>
      <p class="page-subtitle">
        {mode === "daily"
          ? "Ringkasan omzet harian, metode pembayaran, layanan terlaris, dan stok menipis."
          : "Analisis omzet, tren harian, kategori layanan, dan jam sibuk dalam rentang tanggal."}
      </p>
    </div>

    <div class="header-right">
      <div
        class="segmented-track"
        use:segmentedIndicator
        role="tablist"
        aria-label="Mode laporan"
      >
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
    <div
      id="panel-daily"
      class="tab-panel"
      role="tabpanel"
      aria-labelledby="tab-daily"
    >
      <section
        class="card controls-bar"
        aria-label="Kontrol tanggal laporan harian"
      >
        <div class="date-controls">
          <div
            class="segmented-track"
            use:segmentedIndicator
            role="radiogroup"
            aria-label="Pilihan tanggal cepat"
          >
            <button
              type="button"
              role="radio"
              aria-checked={selectedDate === offsetLocalISO(-1)}
              class={[
                "segmented-option",
                selectedDate === offsetLocalISO(-1) && "active",
              ]}
              onclick={() => pickDailyDate(offsetLocalISO(-1))}
            >
              Kemarin
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={selectedDate === todayLocalISO()}
              class={[
                "segmented-option",
                selectedDate === todayLocalISO() && "active",
              ]}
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
        <div
          class="kpi-grid"
          aria-busy="true"
          aria-label="Memuat ringkasan harian"
        >
          {#each [1, 2, 3, 4] as idx (idx)}
            <div class="card skeleton-tile">
              <span class="skeleton-bar w-label"></span>
              <span class="skeleton-bar w-figure"></span>
              <span class="skeleton-bar w-meta"></span>
            </div>
          {/each}
        </div>
        <div class="report-grid" aria-hidden="true">
          {#each [1, 2] as idx (idx)}
            <div class="card skeleton-card">
              <span class="skeleton-bar w-title"></span>
              <span class="skeleton-bar w-body"></span>
            </div>
          {/each}
        </div>
        <div class="card state-box" role="status">Memuat laporan harian…</div>
      {:else if report}
        <div class="date-banner">
          Menampilkan laporan untuk
          <span class="date-emphasis">{formatDateLong(report.date)}</span>
          (transaksi batal tidak dihitung pada omzet).
        </div>

        {#if dailyAuxError}
          <ErrorBanner
            message={`Sebagian data pembatalan gagal dimuat: ${dailyAuxError}`}
            onretry={loadDailyReport}
          />
        {/if}

        <!-- Baris 1: 4 StatTile -->
        <section class="kpi-grid" aria-label="Ringkasan harian">
          <StatTile
            label="Total omzet"
            value={formatTileCurrency(report.revenue)}
            delta={dailyRevenueDelta}
            deltaLabel="dibanding hari sebelumnya"
          />
          <StatTile
            label="Transaksi selesai"
            value={formatQty(report.transactionCount, 0)}
            delta={dailyTxDelta}
            deltaLabel="dibanding hari sebelumnya"
          />
          <StatTile
            label="Rata-rata per transaksi"
            value={formatTileCurrency(Math.round(dailyBasket))}
            delta={dailyBasketDelta}
            deltaLabel="dibanding hari sebelumnya"
          />
          <StatTile
            label="Tingkat pembatalan"
            value={dailyAuxLoaded
              ? `${formatQty(dailyCancel.rate * 100, 1)}%`
              : "-"}
            delta={dailyCancelDelta}
            invert
            deltaLabel="dibanding hari sebelumnya"
          />
        </section>

        <!-- Baris 2: Metode pembayaran (Donut) + Stok menipis -->
        <div class="report-grid">
          <ChartCard
            title="Metode pembayaran"
            subtitle="Porsi omzet menurut cara bayar"
          >
            <DonutChart
              rows={dailyPaymentRows}
              formatValue={formatRupiah}
              label="Komposisi metode pembayaran harian"
            />
          </ChartCard>

          <div class="section-block">
            <section class="card panel" aria-label="Stok menipis saat ini">
              <div class="panel-head">
                <div class="panel-head-title">
                  <h2 class="panel-title">Stok menipis saat ini</h2>
                  {#if report.lowStock.length > 0}
                    <span class="badge tactile-badge badge-warning tabular">
                      {formatQty(report.lowStock.length, 0)} item
                    </span>
                  {/if}
                </div>
                <a href="/stok" class="btn btn-secondary tactile-btn-card">
                  Kelola stok
                </a>
              </div>
              {#if report.lowStock.length === 0}
                <p class="ok-note">
                  Semua stok bahan berada di atas batas minimum.
                </p>
              {:else}
                <ul class="low-list">
                  {#each pagedLowStock as stk (stk.id)}
                    <li class="low-item">
                      <span class="low-name cell-truncate" title={stk.name}>
                        {stk.name}
                      </span>
                      <span class="badge tactile-badge badge-warning tabular">
                        Sisa {formatQty(stk.qty)} / min {formatQty(stk.minQty)}
                        {stk.unit}
                      </span>
                    </li>
                  {/each}
                </ul>
              {/if}
            </section>
            {#if dailyLowStockTotalPages > 1}
              {@const lowStart = (lowStockPage - 1) * LOW_STOCK_PAGE_SIZE + 1}
              {@const lowEnd = Math.min(
                lowStockPage * LOW_STOCK_PAGE_SIZE,
                report.lowStock.length,
              )}
              <nav class="table-pager" aria-label="Navigasi stok menipis">
                <span class="pager-count tabular">
                  Menampilkan {lowStart}-{lowEnd} dari {report.lowStock.length}
                </span>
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
                    onclick={() =>
                      (lowStockPage = Math.min(
                        dailyLowStockTotalPages,
                        lowStockPage + 1,
                      ))}
                  >
                    Berikutnya
                  </button>
                </div>
              </nav>
            {/if}
          </div>
        </div>

        <!-- Baris 3: Layanan teratas + Kategori -->
        <div class="report-grid">
          <ChartCard
            title="Layanan teratas"
            subtitle={dailyServiceMetric === "qty"
              ? "Peringkat menurut jumlah terjual"
              : "Peringkat menurut total omzet"}
          >
            {#snippet actions()}
              <div class="mini-toggle" role="group" aria-label="Metrik layanan harian">
                <button
                  type="button"
                  class={["mini-btn", dailyServiceMetric === "total" && "active"]}
                  aria-pressed={dailyServiceMetric === "total"}
                  onclick={() => (dailyServiceMetric = "total")}
                >
                  Omzet
                </button>
                <button
                  type="button"
                  class={["mini-btn", dailyServiceMetric === "qty" && "active"]}
                  aria-pressed={dailyServiceMetric === "qty"}
                  onclick={() => (dailyServiceMetric = "qty")}
                >
                  Qty
                </button>
              </div>
            {/snippet}
            <BarList
              rows={dailyTopServices}
              maxItems={6}
              formatValue={dailyServiceMetric === "qty"
                ? (v) => formatQty(v, 0)
                : formatRupiah}
              label="Layanan teratas harian"
            />
          </ChartCard>

          <ChartCard
            title="Omzet per kategori"
            subtitle="Pendapatan harian per kategori layanan"
          >
            {#if servicesError}
              <p class="card-error wrap-word" role="alert">
                Gagal memuat daftar layanan untuk pengelompokan kategori: {servicesError}
              </p>
            {:else}
              <BarList
                rows={dailyCategoryRows}
                maxItems={7}
                formatValue={formatRupiah}
                label="Omzet harian per kategori"
              />
            {/if}
          </ChartCard>
        </div>

        <!-- Tabel Rincian Per Layanan -->
        <section class="section-block" aria-labelledby="daily-service-heading">
          <div class="section-heading-row">
            <h2 id="daily-service-heading" class="section-heading">
              Rincian per layanan
            </h2>
          </div>
          {#if report.byService.length === 0}
            <EmptyState
              title="Belum ada penjualan layanan pada tanggal ini"
              description="Transaksi yang selesai pada tanggal terpilih akan dirangkum di tabel ini."
            />
          {:else}
            <div
              class="table-wrap"
              role="region"
              aria-label="Rincian penjualan per layanan"
            >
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
                        <span class="cell-truncate" title={srv.name}>
                          {srv.name}
                        </span>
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
              {@const srvEnd = Math.min(
                dailyServicePage * SERVICE_PAGE_SIZE,
                report.byService.length,
              )}
              <nav
                class="table-pager"
                aria-label="Navigasi rincian layanan harian"
              >
                <span class="pager-count tabular">
                  Menampilkan {srvStart}-{srvEnd} dari {report.byService.length}
                </span>
                <div class="pager-actions">
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={dailyServicePage <= 1}
                    onclick={() =>
                      (dailyServicePage = Math.max(1, dailyServicePage - 1))}
                  >
                    Sebelumnya
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={dailyServicePage >= dailyServiceTotalPages}
                    onclick={() =>
                      (dailyServicePage = Math.min(
                        dailyServiceTotalPages,
                        dailyServicePage + 1,
                      ))}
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
    <div
      id="panel-range"
      class="tab-panel"
      role="tabpanel"
      aria-labelledby="tab-range"
    >
      <!-- Range Mode Controls -->
      <section class="card controls-bar" aria-label="Filter rentang tanggal">
        <div class="range-controls">
          <div
            class="segmented-track"
            use:segmentedIndicator
            role="radiogroup"
            aria-label="Pilihan rentang cepat"
          >
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "today"}
              class={[
                "segmented-option",
                activePreset === "today" && "active",
              ]}
              onclick={() => applyRangePreset("today")}
            >
              Hari ini
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "7days"}
              class={[
                "segmented-option",
                activePreset === "7days" && "active",
              ]}
              onclick={() => applyRangePreset("7days")}
            >
              7 hari
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "thisMonth"}
              class={[
                "segmented-option",
                activePreset === "thisMonth" && "active",
              ]}
              onclick={() => applyRangePreset("thisMonth")}
            >
              Bulan ini
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activePreset === "lastMonth"}
              class={[
                "segmented-option",
                activePreset === "lastMonth" && "active",
              ]}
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
                aria-describedby={rangeValidationError
                  ? "laporan-range-error"
                  : undefined}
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
                aria-describedby={rangeValidationError
                  ? "laporan-range-error"
                  : undefined}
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
          <p
            id="laporan-range-error"
            class="range-inline-error wrap-word"
            role="alert"
          >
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
        <div
          class="kpi-grid"
          aria-busy="true"
          aria-label="Memuat ringkasan rentang tanggal"
        >
          {#each [1, 2, 3, 4] as idx (idx)}
            <div class="card skeleton-tile">
              <span class="skeleton-bar w-label"></span>
              <span class="skeleton-bar w-figure"></span>
              <span class="skeleton-bar w-meta"></span>
            </div>
          {/each}
        </div>
        <div class="card skeleton-card" aria-hidden="true">
          <span class="skeleton-bar w-title"></span>
          <span class="skeleton-bar w-chart"></span>
        </div>
        <div class="report-grid" aria-hidden="true">
          {#each [1, 2] as idx (idx)}
            <div class="card skeleton-card">
              <span class="skeleton-bar w-title"></span>
              <span class="skeleton-bar w-body"></span>
            </div>
          {/each}
        </div>
        <div class="card state-box" role="status">
          Memuat laporan rentang tanggal…
        </div>
      {:else if rangeReport}
        <div class="date-banner">
          Menampilkan laporan
          <span class="date-emphasis">
            {formatDateShort(rangeReport.dateFrom)}
          </span>
          sampai
          <span class="date-emphasis">
            {formatDateShort(rangeReport.dateTo)}
          </span>
          ({formatQty(filledCurrentDays.length, 0)} hari •
          {formatQty(activeDaysCount, 0)} hari ada transaksi • rata-rata
          <span class="date-emphasis tabular">
            {formatRupiah(Math.round(rangeAveragePerDay))}
          </span>/hari).
        </div>

        {#if rangeTxError}
          <ErrorBanner
            message={`Sebagian data transaksi gagal dimuat untuk jam sibuk & pembatalan: ${rangeTxError}`}
            onretry={() => loadRangeReport()}
          />
        {/if}

        <!-- Baris 1: 4 StatTile -->
        <section class="kpi-grid" aria-label="Ringkasan rentang tanggal">
          <StatTile
            label="Total omzet"
            value={formatTileCurrency(rangeReport.revenue)}
            delta={rangeRevenueDelta}
            sparkline={filledCurrentDays.length > 1
              ? filledCurrentDays.map((d) => d.total)
              : []}
          />
          <StatTile
            label="Transaksi selesai"
            value={formatQty(rangeReport.transactionCount, 0)}
            delta={rangeTxDelta}
            sparkline={filledCurrentDays.length > 1
              ? filledCurrentDays.map((d) => d.count)
              : []}
          />
          <StatTile
            label="Rata-rata per transaksi"
            value={formatTileCurrency(Math.round(rangeBasket))}
            delta={rangeBasketDelta}
            sparkline={filledCurrentDays.length > 1
              ? filledCurrentDays.map((d) =>
                  Math.round(averageBasket(d.total, d.count)),
                )
              : []}
          />
          <StatTile
            label="Tingkat pembatalan"
            value={rangeTxLoaded
              ? `${formatQty(rangeCancel.rate * 100, 1)}%`
              : "-"}
            delta={rangeCancelDelta}
            invert
            sparkline={rangeCancelSpark}
          />
        </section>

        <!-- Baris 2: TrendChart omzet (lebar penuh, dengan pembanding) -->
        <ChartCard
          title="Tren omzet harian"
          subtitle={`Omzet harian ${formatDateShort(rangeReport.dateFrom)} sampai ${formatDateShort(rangeReport.dateTo)}`}
        >
          {#snippet actions()}
            {#if canShowMovingAverage}
              <div
                class="mini-toggle"
                role="group"
                aria-label="Garis pembanding tren"
              >
                <button
                  type="button"
                  class={[
                    "mini-btn",
                    effectiveTrendMode === "previous" && "active",
                  ]}
                  aria-pressed={effectiveTrendMode === "previous"}
                  onclick={() => (trendComparisonMode = "previous")}
                >
                  Periode lalu
                </button>
                <button
                  type="button"
                  class={["mini-btn", effectiveTrendMode === "ma7" && "active"]}
                  aria-pressed={effectiveTrendMode === "ma7"}
                  onclick={() => (trendComparisonMode = "ma7")}
                >
                  Rata-rata 7 hari
                </button>
              </div>
            {/if}
          {/snippet}
          {#if rangeReport.transactionCount === 0 && (!prevRangeReport || prevRangeReport.transactionCount === 0)}
            <p class="empty-card-note">
              Belum ada omzet pada periode ini maupun periode pembanding.
            </p>
          {:else}
            <TrendChart
              points={trendPoints}
              formatValue={formatRupiah}
              label={`Tren omzet harian dari ${rangeReport.dateFrom} sampai ${rangeReport.dateTo}`}
              comparisonLabel={trendComparisonLabel}
            />
          {/if}
        </ChartCard>

        <!-- Baris 3: Donut metode pembayaran + BarList layanan teratas -->
        <div class="report-grid">
          <ChartCard
            title="Metode pembayaran"
            subtitle="Porsi omzet menurut cara bayar"
          >
            <DonutChart
              rows={rangePaymentRows}
              formatValue={formatRupiah}
              label="Komposisi metode pembayaran"
            />
          </ChartCard>

          <ChartCard
            title="Layanan teratas"
            subtitle={rangeServiceMetric === "qty"
              ? "Peringkat menurut jumlah terjual"
              : "Peringkat menurut total omzet"}
          >
            {#snippet actions()}
              <div
                class="mini-toggle"
                role="group"
                aria-label="Metrik layanan rentang tanggal"
              >
                <button
                  type="button"
                  class={[
                    "mini-btn",
                    rangeServiceMetric === "total" && "active",
                  ]}
                  aria-pressed={rangeServiceMetric === "total"}
                  onclick={() => (rangeServiceMetric = "total")}
                >
                  Omzet
                </button>
                <button
                  type="button"
                  class={[
                    "mini-btn",
                    rangeServiceMetric === "qty" && "active",
                  ]}
                  aria-pressed={rangeServiceMetric === "qty"}
                  onclick={() => (rangeServiceMetric = "qty")}
                >
                  Qty
                </button>
              </div>
            {/snippet}
            <BarList
              rows={rangeTopServices}
              maxItems={6}
              formatValue={rangeServiceMetric === "qty"
                ? (v) => formatQty(v, 0)
                : formatRupiah}
              label="Layanan teratas"
            />
          </ChartCard>
        </div>

        <!-- Baris 4: BarList kategori + Heatmap jam sibuk -->
        <div class="report-grid">
          <ChartCard
            title="Omzet per kategori"
            subtitle="Distribusi pendapatan menurut kategori layanan"
          >
            {#if servicesError}
              <p class="card-error wrap-word" role="alert">
                Gagal memuat daftar layanan untuk pengelompokan kategori: {servicesError}
              </p>
            {:else}
              <BarList
                rows={rangeCategoryRows}
                maxItems={7}
                formatValue={formatRupiah}
                label="Omzet per kategori layanan"
              />
            {/if}
          </ChartCard>

          <ChartCard
            title="Jam sibuk transaksi"
            subtitle="Jumlah transaksi selesai menurut hari dan jam (WIB)"
          >
            {#if rangeTxError}
              <p class="card-error wrap-word" role="alert">
                Gagal memuat riwayat transaksi untuk jam sibuk: {rangeTxError}
              </p>
            {:else if heatmapTotalCount === 0}
              <p class="empty-card-note">
                Belum ada transaksi selesai pada rentang tanggal ini.
              </p>
            {:else}
              <Heatmap
                matrix={heatmapMatrix}
                formatValue={(v) => `${formatQty(v, 0)} trx`}
                label="Jam sibuk transaksi per hari dan jam"
              />
            {/if}
          </ChartCard>
        </div>

        <!-- Tabel-tabel rincian di bawah -->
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
              <p class="muted-note">
                Tidak ada hari dengan transaksi pada rentang ini.
              </p>
            </div>
          {:else}
            <div
              class="table-wrap"
              role="region"
              aria-label="Rincian omzet per hari"
            >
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
                      <td class="col-ident tabular nowrap-cell">
                        {formatDateShort(d.date)}
                      </td>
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
              {@const dEnd = Math.min(
                dailyRowsPage * DAILY_PAGE_SIZE,
                visibleDailyRows.length,
              )}
              <nav
                class="table-pager"
                aria-label="Navigasi rincian per hari"
              >
                <span class="pager-count tabular">
                  Menampilkan {dStart}-{dEnd} dari {visibleDailyRows.length}
                </span>
                <div class="pager-actions">
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={dailyRowsPage <= 1}
                    onclick={() =>
                      (dailyRowsPage = Math.max(1, dailyRowsPage - 1))}
                  >
                    Sebelumnya
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={dailyRowsPage >= dailyRowsTotalPages}
                    onclick={() =>
                      (dailyRowsPage = Math.min(
                        dailyRowsTotalPages,
                        dailyRowsPage + 1,
                      ))}
                  >
                    Berikutnya
                  </button>
                </div>
              </nav>
            {/if}
          {/if}
        </section>

        <section
          class="section-block"
          aria-labelledby="range-service-heading"
        >
          <div class="section-heading-row">
            <h2 id="range-service-heading" class="section-heading">
              Rincian per layanan
            </h2>
          </div>
          {#if rangeReport.byService.length === 0}
            <EmptyState
              title="Belum ada penjualan layanan pada rentang tanggal ini"
              description="Transaksi yang selesai dalam rentang terpilih akan dirangkum di tabel ini."
            />
          {:else}
            <div
              class="table-wrap"
              role="region"
              aria-label="Rincian penjualan per layanan"
            >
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
                        <span class="cell-truncate" title={srv.name}>
                          {srv.name}
                        </span>
                      </td>
                      <td class="tabular">{formatQty(srv.qty, 0)}</td>
                      <td class="tabular">{formatRupiah(srv.total)}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            {#if rangeServiceTotalPages > 1}
              {@const rsStart =
                (rangeServicePage - 1) * SERVICE_PAGE_SIZE + 1}
              {@const rsEnd = Math.min(
                rangeServicePage * SERVICE_PAGE_SIZE,
                rangeReport.byService.length,
              )}
              <nav
                class="table-pager"
                aria-label="Navigasi rincian layanan rentang"
              >
                <span class="pager-count tabular">
                  Menampilkan {rsStart}-{rsEnd} dari
                  {rangeReport.byService.length}
                </span>
                <div class="pager-actions">
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={rangeServicePage <= 1}
                    onclick={() =>
                      (rangeServicePage = Math.max(1, rangeServicePage - 1))}
                  >
                    Sebelumnya
                  </button>
                  <button
                    type="button"
                    class="btn btn-secondary tactile-btn"
                    disabled={rangeServicePage >= rangeServiceTotalPages}
                    onclick={() =>
                      (rangeServicePage = Math.min(
                        rangeServiceTotalPages,
                        rangeServicePage + 1,
                      ))}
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
    --laporan-well: var(--tactile-well);
    --laporan-well-focus: var(--bg-hover);
    --laporan-focus-ring: var(--focus-ring);
    --laporan-control-h: var(--control-height);
    --laporan-row-h: 38px;
    --laporan-text-field: var(--text-sm);

    max-width: 1280px;
    gap: var(--space-6);
    padding: var(--space-6) var(--space-5) var(--space-8);
  }

  @media screen and (max-width: 47.99rem) {
    .laporan-page {
      --laporan-control-h: 44px;
      --laporan-row-h: 44px;
      padding: var(--space-4);
      gap: var(--space-4);
    }
  }

  @media screen and (max-width: 479px) {
    .laporan-page {
      padding: var(--space-3);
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
    max-width: 100%;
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
    --seg-indicator-bg: var(--tactile-raised);
    --seg-indicator-shadow: var(--shadow-button);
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
      color var(--motion-fast) var(--ease-out),
      transform var(--motion-fast) var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .segmented-option:hover:not(.active) {
      color: var(--text-primary);
    }
  }

  .segmented-option.active {
    color: var(--text-primary);
  }

  .segmented-option:active {
    transform: scale(var(--press-scale));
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
    background: var(--tactile-raised);
    color: var(--text-primary);
    box-shadow: var(--shadow-button);
    transition:
      background-color var(--motion-fast) var(--ease-out),
      transform var(--motion-fast) var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .tactile-btn:hover:not(:disabled),
    .tactile-btn-card:hover:not(:disabled) {
      background: var(--bg-hover);
    }
  }

  .tactile-btn:active:not(:disabled),
  .tactile-btn-card:active:not(:disabled) {
    transform: scale(var(--press-scale));
  }

  .tactile-btn:focus-visible,
  .tactile-btn-card:focus-visible {
    outline: 2px solid var(--laporan-focus-ring);
    outline-offset: 2px;
  }

  .mini-toggle {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    gap: 2px;
    border-radius: var(--radius-sm);
    background: var(--laporan-well);
    max-width: 100%;
  }

  .mini-btn {
    border: 0;
    border-radius: calc(var(--radius-sm) - 2px);
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--text-xs);
    line-height: 16px;
    font-weight: 500;
    padding: 5px 10px;
    white-space: nowrap;
    transition:
      background-color var(--motion-fast) var(--ease-out),
      color var(--motion-fast) var(--ease-out),
      transform var(--motion-fast) var(--ease-out);
  }

  .mini-btn.active {
    background: var(--tactile-raised);
    color: var(--text-primary);
    box-shadow: var(--shadow-button);
  }

  @media (hover: hover) and (pointer: fine) {
    .mini-btn:hover:not(.active) {
      color: var(--text-primary);
    }
  }

  .mini-btn:active {
    transform: scale(var(--press-scale));
  }

  .mini-btn:focus-visible {
    outline: 2px solid var(--laporan-focus-ring);
    outline-offset: 2px;
  }

  .tab-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-width: 0;
  }

  .laporan-page .card {
    border: none;
    border-radius: var(--radius-md);
    background: var(--tactile-card);
    box-shadow: var(--shadow-card);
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
    max-width: 100%;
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
      background-color var(--motion-fast) var(--ease-out),
      box-shadow var(--motion-fast) var(--ease-out);
  }

  .well-input:focus {
    background: var(--laporan-well-focus);
    outline: none;
    box-shadow: 0 0 0 2px var(--laporan-focus-ring);
  }

  .well-input[aria-invalid="true"] {
    box-shadow: var(--ring-input-error);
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
    padding: var(--space-5);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .empty-card-note {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-muted);
  }

  .card-error {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--danger);
  }

  .date-banner {
    font-size: var(--text-sm);
    line-height: 20px;
    color: var(--text-secondary);
  }

  .date-emphasis {
    color: var(--text-primary);
    font-weight: 500;
  }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .skeleton-tile {
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }

  .skeleton-card {
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .skeleton-bar {
    display: inline-block;
    border-radius: var(--radius-sm);
    background: var(--laporan-well);
    max-width: 100%;
  }

  .skeleton-bar.w-label {
    width: 96px;
    height: 14px;
  }

  .skeleton-bar.w-figure {
    width: 132px;
    height: 28px;
  }

  .skeleton-bar.w-meta {
    width: 150px;
    height: 12px;
  }

  .skeleton-bar.w-title {
    width: 160px;
    height: 18px;
  }

  .skeleton-bar.w-chart {
    width: 100%;
    height: 180px;
  }

  .skeleton-bar.w-body {
    width: 100%;
    height: 120px;
  }

  @media (prefers-reduced-motion: no-preference) {
    .skeleton-bar {
      animation: laporan-pulse 1.2s ease-in-out infinite alternate;
    }
  }

  @keyframes laporan-pulse {
    from {
      opacity: 0.55;
    }
    to {
      opacity: 1;
    }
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

  .panel-head-title {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .panel-title {
    font-size: var(--text-base);
    line-height: 24px;
    font-weight: 600;
    color: var(--text-primary);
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
    box-shadow: var(--shadow-badge);
  }

  .laporan-page .table-wrap {
    border: var(--laporan-hairline) solid var(--laporan-line);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--shadow-table);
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

  .report-table td.tabular {
    white-space: nowrap;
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

  /* 4 kolom di >=1280, 2 kolom di 1024, 1 kolom di 320 */
  @media (max-width: 1279px) {
    .kpi-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 960px) {
    .report-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  @media (max-width: 639px) {
    .header-right,
    .header-right .segmented-track {
      width: 100%;
    }

    .header-right .segmented-option {
      flex: 1;
      text-align: center;
    }

    .range-controls .segmented-track {
      width: 100%;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      grid-auto-flow: row;
      height: auto;
      border-radius: var(--radius-md);
      --seg-indicator-radius: var(--radius-sm);
    }

    .range-controls .segmented-option {
      border-radius: var(--radius-sm);
    }

    .panel-head .tactile-btn-card {
      width: 100%;
    }

    .kpi-grid {
      grid-template-columns: minmax(0, 1fr);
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
