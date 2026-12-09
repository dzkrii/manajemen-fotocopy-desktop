<script lang="ts">
  /**
   * Pager di bawah tabel (di luar kartu tabel), sama polanya dengan Riwayat.
   * Tidak merender apa pun bila hanya ada satu halaman.
   *
   * Pemakaian: <Pager bind:page total={items.length} pageSize={20} label="layanan" />
   * Potong data sendiri: items.slice((page - 1) * pageSize, page * pageSize).
   */
  interface Props {
    page: number;
    total: number;
    pageSize: number;
    /** Kata benda untuk aria-label dan ringkasan, mis. "layanan" atau "pergerakan stok". */
    label: string;
  }

  let { page = $bindable(1), total, pageSize, label }: Props = $props();

  const totalPages = $derived(Math.max(1, Math.ceil(total / pageSize)));
  const safePage = $derived(Math.min(Math.max(1, page), totalPages));
  const start = $derived(total === 0 ? 0 : (safePage - 1) * pageSize + 1);
  const end = $derived(Math.min(safePage * pageSize, total));

  // Jaga halaman tetap valid saat data menyusut (mis. setelah filter atau hapus).
  $effect(() => {
    if (page !== safePage) page = safePage;
  });
</script>

{#if totalPages > 1}
  <nav class="table-pager" aria-label={`Navigasi halaman ${label}`}>
    <span class="pager-count tabular">Menampilkan {start}–{end} dari {total}</span>
    <div class="pager-actions">
      <button
        type="button"
        class="btn btn-secondary"
        disabled={safePage <= 1}
        onclick={() => (page = safePage - 1)}
      >
        Sebelumnya
      </button>
      <span class="pager-page tabular" aria-live="polite">{safePage} / {totalPages}</span>
      <button
        type="button"
        class="btn btn-secondary"
        disabled={safePage >= totalPages}
        onclick={() => (page = safePage + 1)}
      >
        Berikutnya
      </button>
    </div>
  </nav>
{/if}

<style>
  .table-pager {
    margin-top: 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .pager-count,
  .pager-page {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-secondary);
  }

  .pager-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
</style>
