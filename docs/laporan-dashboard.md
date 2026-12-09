# Spesifikasi dashboard Laporan

Tujuan: halaman Laporan (`src/routes/laporan/+page.svelte`) menjadi dashboard data yang rapi dengan grafik. Tanpa dependensi baru (SVG buatan sendiri), tanpa perubahan Rust, hanya token warna (tidak ada warna literal di luar `tokens.css`). Teks UI bahasa Indonesia, sentence case, "…" bukan "...", tanpa em dash. Harus bagus di 4 tema (terang, krem, gelap, malam) dan lebar 320/1024/1280px. Ikuti skill dataviz (`/tmp/claude-1000/bundled-skills/2.1.340/5984081ade2f048218f8dce6de7f86f2/dataviz`, baca `references/*.md`, validasi palet dengan `scripts/validate_palette.js`).

## Kepemilikan berkas (tidak boleh tumpang tindih)

- Worker A (grafik): `src/lib/components/charts/*` + token palet grafik di `src/lib/styles/tokens.css` (awalan `--chart-*`).
- Worker B (agregasi): `src/lib/reports/*` + testnya (`*.test.ts`).
- Worker C (integrasi, fase 2): `src/routes/laporan/+page.svelte`.

## Kontrak agregasi (`src/lib/reports/index.ts`, fungsi murni, tanpa Tauri)

```ts
previousRange(from: string, to: string): { from: string; to: string } // rentang sama panjang tepat sebelumnya, format YYYY-MM-DD
delta(current: number, previous: number): { abs: number; pct: number | null } // pct null jika previous = 0
byCategory(items: {serviceId:string; qty:number; total:number}[], services: Service[]): {category:string; qty:number; total:number}[]
hourWeekdayMatrix(txs: Transaction[]): number[][] // [weekday 0=Senin..6=Minggu][hour 0..23] = jumlah transaksi, waktu lokal WIB dari createdAt
cancelStats(txs: Transaction[]): { total:number; cancelled:number; rate:number }
averageBasket(total: number, count: number): number
movingAverage(values: number[], window: number): (number|null)[]
topNWithOthers<T extends {label:string; value:number}>(rows: T[], n: number): {label:string; value:number}[] // sisanya dilipat jadi "Lainnya"
fillDays(days: RangeReportDay[], from: string, to: string): RangeReportDay[] // hari kosong diisi 0
```

## Komponen grafik (`src/lib/components/charts/`)

`TrendChart.svelte` (garis/area, crosshair + tooltip, opsional seri pembanding putus-putus), `BarList.svelte` (bar horizontal berlabel, top-N), `DonutChart.svelte` (porsi, legenda + label langsung), `Heatmap.svelte` (hari x jam, skala sekuensial satu hue), `StatTile.svelte` (angka utama, delta dengan ikon + teks, sparkline opsional), `ChartCard.svelte` (bingkai kartu: judul, subjudul, slot aksi, tampilan tabel alternatif). Semua mendukung hover/fokus keyboard, `aria` yang benar, tampilan tabel, `prefers-reduced-motion`, dan format Rupiah/angka lewat util yang sudah ada.

## Tata letak halaman (fase 2)

Baris 1: 4 StatTile (omzet, transaksi, rata-rata per transaksi, tingkat pembatalan) dengan delta vs periode sebelumnya. Baris 2: TrendChart omzet (lebar penuh, dengan pembanding). Baris 3: Donut metode pembayaran + BarList layanan teratas. Baris 4: BarList kategori + Heatmap jam sibuk. Tabel yang sudah ada tetap di bawah. Mode Harian tetap berfungsi (tampilkan hanya yang relevan).
