<script lang="ts">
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

  let mode = $state<ReportMode>("daily");
  let tabDailyEl = $state<HTMLButtonElement | null>(null);
  let tabRangeEl = $state<HTMLButtonElement | null>(null);

  // Daily mode state
  let selectedDate = $state(todayLocalISO());
  let report = $state<DailyReport | null>(null);
  let loading = $state(true);
  let error = $state<string | null>(null);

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

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Laporan</h1>
      <p class="page-subtitle">
        {mode === "daily"
          ? "Ringkasan omzet harian, metode pembayaran, layanan terlaris, dan stok menipis"
          : "Analisis omzet dan tren penjualan harian dalam rentang tanggal"}
      </p>
    </div>

    <div class="header-right">
      <div class="mode-switch" role="tablist" aria-label="Mode laporan">
        <button
          bind:this={tabDailyEl}
          id="tab-daily"
          type="button"
          role="tab"
          tabindex={mode === "daily" ? 0 : -1}
          aria-selected={mode === "daily"}
          aria-controls="panel-daily"
          class={["mode-btn", mode === "daily" && "active"]}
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
          class={["mode-btn", mode === "range" && "active"]}
          onclick={() => switchMode("range")}
          onkeydown={handleTabKeydown}
        >
          Rentang Tanggal
        </button>
      </div>
    </div>
  </header>

  {#if mode === "daily"}
    <div id="panel-daily" class="tab-panel" role="tabpanel" aria-labelledby="tab-daily">
      <section class="card controls-bar" aria-label="Kontrol tanggal laporan harian">
        <div class="date-controls">
          <div class="preset-group" role="group" aria-label="Pilihan tanggal cepat">
            <button
              type="button"
              class={["btn btn-sm", selectedDate === offsetLocalISO(-1) ? "btn-primary" : "btn-secondary"]}
              aria-pressed={selectedDate === offsetLocalISO(-1)}
              onclick={() => pickDailyDate(offsetLocalISO(-1))}
            >
              Kemarin
            </button>
            <button
              type="button"
              class={["btn btn-sm", selectedDate === todayLocalISO() ? "btn-primary" : "btn-secondary"]}
              aria-pressed={selectedDate === todayLocalISO()}
              onclick={() => pickDailyDate(todayLocalISO())}
            >
              Hari Ini
            </button>
          </div>
          <label class="inline-date-field">
            <span class="field-label">Tanggal</span>
            <input
              type="date"
              name="dailyDate"
              class="input date-input"
              bind:value={selectedDate}
              onchange={loadDailyReport}
            />
          </label>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            onclick={loadDailyReport}
            disabled={loading}
          >
            <Icon name="refresh" size={14} />
            Muat Ulang
          </button>
        </div>
      </section>

      {#if error}
        <ErrorBanner message={error} onretry={loadDailyReport} />
      {:else if loading}
        <div class="card state-box" role="status">Memuat laporan harian…</div>
      {:else if report}
        <div class="date-banner">
          Menampilkan laporan untuk <strong>{formatDateLong(report.date)}</strong> (transaksi batal tidak dihitung)
        </div>

        <!-- KPI Cards -->
        <section class="kpi-grid" aria-label="Ringkasan harian">
          <div class="card kpi-card">
            <div class="kpi-label">Total Omzet</div>
            <div class="kpi-value tabular wrap-word">{formatRupiah(report.revenue)}</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-label">Transaksi Selesai</div>
            <div class="kpi-value tabular">{formatQty(report.transactionCount, 0)}</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-label">Rata-rata / Transaksi</div>
            <div class="kpi-value tabular wrap-word">{formatRupiah(averagePerTransaction)}</div>
          </div>

          <div class={["card kpi-card", report.lowStock.length > 0 && "kpi-warn"]}>
            <div class="kpi-label">Item Stok Menipis</div>
            <div class="kpi-value tabular">{formatQty(report.lowStock.length, 0)}</div>
          </div>
        </section>

        <div class="report-grid">
          <!-- Per Metode Pembayaran -->
          <section class="card panel">
            <h2 class="panel-title">Per Metode Pembayaran</h2>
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
                        {pm.count} trx • <strong>{formatRupiah(pm.total)}</strong> ({pct}%)
                      </span>
                    </div>
                    <div class="bar-track" aria-hidden="true">
                      <div class="bar-fill" style:width={`${pct}%`}></div>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </section>

          <!-- Stok Menipis -->
          <section class="card panel">
            <div class="panel-head">
              <h2 class="panel-title">Stok Menipis Saat Ini</h2>
              <a href="/stok" class="btn btn-secondary btn-sm">Kelola Stok</a>
            </div>
            {#if report.lowStock.length === 0}
              <p class="ok-note">Semua stok bahan berada di atas batas minimum.</p>
            {:else}
              <ul class="low-list">
                {#each report.lowStock as stk (stk.id)}
                  <li class="low-item">
                    <span class="low-name wrap-word">{stk.name}</span>
                    <span class="badge badge-warning tabular">
                      Sisa {formatQty(stk.qty)} / min {formatQty(stk.minQty)} {stk.unit}
                    </span>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>
        </div>

        <!-- Per Layanan -->
        <section class="card panel">
          <h2 class="panel-title">Rincian Per Layanan</h2>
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
                    <th class="num-col">Qty Terjual</th>
                    <th class="num-col">Total Omzet</th>
                  </tr>
                </thead>
                <tbody>
                  {#each report.byService as srv (srv.serviceId)}
                    <tr>
                      <td class="wrap-word"><strong>{srv.name}</strong></td>
                      <td class="num-col">{formatQty(srv.qty, 0)}</td>
                      <td class="num-col"><strong>{formatRupiah(srv.total)}</strong></td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {/if}
        </section>
      {/if}
    </div>
  {:else}
    <div id="panel-range" class="tab-panel" role="tabpanel" aria-labelledby="tab-range">
      <!-- Range Mode Controls -->
      <section class="card controls-bar" aria-label="Filter rentang tanggal">
        <div class="range-controls">
          <div class="preset-group" role="group" aria-label="Pilihan rentang cepat">
            <button
              type="button"
              class={["btn btn-sm", activePreset === "today" ? "btn-primary" : "btn-secondary"]}
              aria-pressed={activePreset === "today"}
              onclick={() => applyRangePreset("today")}
            >
              Hari Ini
            </button>
            <button
              type="button"
              class={["btn btn-sm", activePreset === "7days" ? "btn-primary" : "btn-secondary"]}
              aria-pressed={activePreset === "7days"}
              onclick={() => applyRangePreset("7days")}
            >
              7 Hari
            </button>
            <button
              type="button"
              class={["btn btn-sm", activePreset === "thisMonth" ? "btn-primary" : "btn-secondary"]}
              aria-pressed={activePreset === "thisMonth"}
              onclick={() => applyRangePreset("thisMonth")}
            >
              Bulan Ini
            </button>
            <button
              type="button"
              class={["btn btn-sm", activePreset === "lastMonth" ? "btn-primary" : "btn-secondary"]}
              aria-pressed={activePreset === "lastMonth"}
              onclick={() => applyRangePreset("lastMonth")}
            >
              Bulan Lalu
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
              <span class="field-label">Dari Tanggal</span>
              <input
                bind:this={rangeFromInputEl}
                type="date"
                name="rangeDateFrom"
                class="input date-input"
                bind:value={dateFrom}
                onchange={handleCustomDateChange}
                aria-invalid={rangeValidationError ? "true" : undefined}
                aria-describedby={rangeValidationError ? "laporan-range-error" : undefined}
              />
            </label>
            <label class="inline-date-field">
              <span class="field-label">Sampai Tanggal</span>
              <input
                type="date"
                name="rangeDateTo"
                class="input date-input"
                bind:value={dateTo}
                onchange={handleCustomDateChange}
                aria-invalid={rangeValidationError ? "true" : undefined}
                aria-describedby={rangeValidationError ? "laporan-range-error" : undefined}
              />
            </label>
            <button
              type="submit"
              class="btn btn-secondary btn-sm"
              aria-disabled={rangeLoading ? "true" : undefined}
              onclick={(e) => {
                if (rangeLoading) e.preventDefault();
              }}
            >
              <Icon name="refresh" size={14} />
              Terapkan
            </button>
          </form>
        </div>

        {#if rangeValidationError}
          <p id="laporan-range-error" class="range-inline-error wrap-word" role="alert">
            <Icon name="alert" size={14} />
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
        <div class="card state-box" role="status">Memuat laporan rentang tanggal…</div>
      {:else if rangeReport}
        <div class="date-banner">
          Menampilkan laporan <strong>{formatDateShort(rangeReport.dateFrom)}</strong> –
          <strong>{formatDateShort(rangeReport.dateTo)}</strong>
          ({formatQty(rangeReport.byDay.length, 0)} hari • {formatQty(activeDaysCount, 0)} hari ada transaksi • transaksi batal tidak dihitung)
        </div>

        <!-- KPI Cards -->
        <section class="kpi-grid" aria-label="Ringkasan rentang tanggal">
          <div class="card kpi-card">
            <div class="kpi-label">Total Omzet</div>
            <div class="kpi-value tabular wrap-word">{formatRupiah(rangeReport.revenue)}</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-label">Transaksi Selesai</div>
            <div class="kpi-value tabular">{formatQty(rangeReport.transactionCount, 0)}</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-label">Rata-rata / Transaksi</div>
            <div class="kpi-value tabular wrap-word">{formatRupiah(rangeAveragePerTransaction)}</div>
          </div>

          <div class="card kpi-card">
            <div class="kpi-label">Rata-rata / Hari</div>
            <div class="kpi-value tabular wrap-word">{formatRupiah(rangeAveragePerDay)}</div>
          </div>
        </section>

        <!-- Daily Chart -->
        <section class="card panel" aria-label="Grafik omzet per hari">
          <div class="panel-head">
            <div>
              <h2 class="panel-title">Grafik Omzet Harian</h2>
              <p class="panel-sub">
                {#if inspectedDay}
                  <span class="tabular">
                    {formatDateLong(inspectedDay.date)}:
                    <strong>{formatRupiah(inspectedDay.total)}</strong>
                    ({formatQty(inspectedDay.count, 0)} transaksi)
                  </span>
                {:else}
                  Arahkan kursor, fokus, atau pilih batang grafik untuk melihat rincian tanggal
                {/if}
              </p>
            </div>
            <span class="badge badge-neutral tabular">
              Puncak: {formatRupiah(maxDayRevenue)}
            </span>
          </div>

          <div
            class="chart-wrap"
            role="region"
            aria-label="Grafik omzet harian"
          >
            <svg
              class={["bar-chart", isChartScrollable && "wide"]}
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
          </div>
          {#if isChartScrollable}
            <p class="scroll-hint">Geser grafik ke samping untuk melihat seluruh rentang hari.</p>
          {/if}
        </section>

        <div class="report-grid">
          <!-- Per Metode Pembayaran -->
          <section class="card panel">
            <h2 class="panel-title">Per Metode Pembayaran</h2>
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
                        {pm.count} trx • <strong>{formatRupiah(pm.total)}</strong> ({pct}%)
                      </span>
                    </div>
                    <div class="bar-track" aria-hidden="true">
                      <div class="bar-fill" style:width={`${pct}%`}></div>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </section>

          <!-- Daftar Per Hari -->
          <section class="card panel">
            <div class="panel-head">
              <h2 class="panel-title">Rincian Per Hari ({formatQty(visibleDailyRows.length, 0)})</h2>
              <label class="checkbox-inline">
                <input type="checkbox" class="checkbox-control" bind:checked={hideEmptyDays} />
                <span>Sembunyikan hari kosong</span>
              </label>
            </div>

            {#if visibleDailyRows.length === 0}
              <p class="muted-note">Tidak ada hari dengan transaksi pada rentang ini.</p>
            {:else}
              <div class="table-wrap daily-table-wrap" role="region" aria-label="Rincian omzet per hari">
                <table class="table report-table">
                  <thead>
                    <tr>
                      <th>Tanggal</th>
                      <th class="num-col">Transaksi</th>
                      <th class="num-col">Omzet</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each visibleDailyRows as d (d.date)}
                      <tr class={[d.count === 0 && "zero-day"]}>
                        <td class="tabular nowrap-cell">{formatDateShort(d.date)}</td>
                        <td class="num-col">{formatQty(d.count, 0)}</td>
                        <td class="num-col">
                          <strong class={[d.total === 0 && "muted-zero"]}>
                            {formatRupiah(d.total)}
                          </strong>
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/if}
          </section>
        </div>

        <!-- Per Layanan -->
        <section class="card panel">
          <h2 class="panel-title">Rincian Per Layanan</h2>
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
                    <th class="num-col">Qty Terjual</th>
                    <th class="num-col">Total Omzet</th>
                  </tr>
                </thead>
                <tbody>
                  {#each rangeReport.byService as srv (srv.serviceId)}
                    <tr>
                      <td class="wrap-word"><strong>{srv.name}</strong></td>
                      <td class="num-col">{formatQty(srv.qty, 0)}</td>
                      <td class="num-col"><strong>{formatRupiah(srv.total)}</strong></td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {/if}
        </section>
      {/if}
    </div>
  {/if}
</div>

<style>
  .header-right {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .mode-switch {
    display: inline-flex;
    padding: 3px;
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    gap: 2px;
  }

  .mode-btn {
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--text-xs);
    font-weight: 600;
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    white-space: nowrap;
  }

  .mode-btn.active {
    background: var(--bg-surface);
    color: var(--text-primary);
    border-color: var(--border);
    box-shadow: var(--shadow-sm);
  }

  .tab-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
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
    gap: var(--space-2);
  }

  .range-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .preset-group {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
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
    gap: 6px;
    min-width: 0;
    max-width: 100%;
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
    font-weight: 600;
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
  }

  .date-banner {
    font-size: var(--text-sm);
    color: var(--text-secondary);
  }

  .kpi-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-3);
  }

  .kpi-card {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .kpi-warn {
    border-color: var(--warning-border);
    background: var(--warning-soft);
  }

  .kpi-label {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-muted);
  }

  .kpi-value {
    font-size: clamp(1.05rem, 1.45vw, 1.25rem);
    font-weight: 800;
    color: var(--text-primary);
    line-height: 1.2;
  }

  .report-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-4);
  }

  .panel {
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .panel-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .panel-title {
    font-size: var(--text-base);
    font-weight: 700;
  }

  .panel-sub {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    margin-top: 2px;
    min-height: 18px;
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
    color: var(--text-muted);
  }

  .grid-line {
    stroke: var(--border);
    stroke-width: 1;
    stroke-dasharray: 3 3;
  }

  .grid-line.axis-base {
    stroke: var(--border-strong);
    stroke-dasharray: none;
  }

  .axis-label {
    fill: var(--text-muted);
    font-size: var(--text-xs);
    font-variant-numeric: tabular-nums;
  }

  .chart-bar {
    fill: var(--accent);
    opacity: 0.85;
  }

  .chart-bar.active {
    opacity: 1;
    fill: var(--accent-hover);
  }

  .hit-target {
    cursor: pointer;
  }

  .hit-target:focus-visible {
    outline: none;
    stroke: var(--accent);
    stroke-width: 2;
    fill: var(--accent-soft);
  }

  .daily-table-wrap {
    max-height: 300px;
    overflow: auto;
    overscroll-behavior: contain;
  }

  .checkbox-inline {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 28px;
    font-size: var(--text-xs);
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
    font-weight: 500;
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
    gap: 6px;
  }

  .method-top {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-2);
    font-size: var(--text-sm);
  }

  .method-name {
    font-weight: 600;
  }

  .method-stats {
    color: var(--text-secondary);
    font-size: var(--text-xs);
  }

  .bar-track {
    height: 8px;
    border-radius: var(--radius-full);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
    overflow: hidden;
  }

  .bar-fill {
    height: 100%;
    background: var(--accent);
    border-radius: var(--radius-full);
  }

  .low-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .low-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: 8px 0;
    border-bottom: 1px solid var(--border);
  }

  .low-item:last-child {
    border-bottom: none;
  }

  .low-name {
    font-size: var(--text-sm);
    font-weight: 600;
    min-width: 0;
  }

  .ok-note {
    font-size: var(--text-sm);
    color: var(--success);
  }

  .muted-note {
    font-size: var(--text-sm);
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

  @media (max-width: 520px) {
    .kpi-grid {
      grid-template-columns: 1fr;
    }

    .panel {
      padding: var(--space-3);
    }

    .report-table th {
      white-space: normal;
      padding: 8px;
    }

    .report-table td {
      padding: 8px;
      font-size: var(--text-xs);
    }
  }
</style>
