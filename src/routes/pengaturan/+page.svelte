<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { BackupFile, BackupInfo, Settings } from "$lib/types";
  import {
    extractErrorMessage,
    formatBytes,
    formatDateTime,
  } from "$lib/utils/format";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";
  import GoogleDriveBackupCard from "$lib/components/GoogleDriveBackupCard.svelte";
  import ThemeSelectorCard from "$lib/components/ThemeSelectorCard.svelte";

  // Settings form state
  let storeName = $state(settingsStore.settings.storeName);
  let storeAddress = $state(settingsStore.settings.storeAddress);
  let storePhone = $state(settingsStore.settings.storePhone);
  let loadingSettings = $state(true);
  let settingsError = $state<string | null>(null);
  let formError = $state<string | null>(null);
  let savingSettings = $state(false);
  let storeNameInputEl = $state<HTMLInputElement | null>(null);

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  // Auto-backups state
  const BACKUP_PAGE_SIZE = 6;
  let backups = $state<BackupFile[]>([]);
  let backupPage = $state(1);
  let loadingBackups = $state(true);
  let backupsError = $state<string | null>(null);

  const backupTotalPages = $derived(
    Math.max(1, Math.ceil(backups.length / BACKUP_PAGE_SIZE)),
  );
  const pagedBackups = $derived.by(() => {
    const safePage = Math.min(backupPage, backupTotalPages);
    const start = (safePage - 1) * BACKUP_PAGE_SIZE;
    return backups.slice(start, start + BACKUP_PAGE_SIZE);
  });
  const backupStart = $derived(backups.length === 0 ? 0 : (backupPage - 1) * BACKUP_PAGE_SIZE + 1);
  const backupEnd = $derived(Math.min(backupPage * BACKUP_PAGE_SIZE, backups.length));

  // Backup actions state
  let exporting = $state(false);
  let backingUpNow = $state(false);
  let confirmImportOpen = $state(false);
  let importing = $state(false);
  let restoreTarget = $state<BackupFile | null>(null);
  let restoring = $state(false);
  let cloudBusy = $state(false);
  let googleBackupCard = $state<GoogleDriveBackupCard | null>(null);
  let lastBackupAction = $state<{ label: string; info: BackupInfo } | null>(null);

  const anyBackupBusy = $derived(
    exporting || backingUpNow || importing || restoring || cloudBusy,
  );

  function syncFormFromSettings(next: Settings) {
    storeName = next.storeName;
    storeAddress = next.storeAddress;
    storePhone = next.storePhone;
    formError = null;
  }

  async function loadSettings() {
    loadingSettings = true;
    settingsError = null;
    try {
      const next = await settingsStore.refresh();
      syncFormFromSettings(next);
    } catch (err) {
      settingsError = extractErrorMessage(err);
    } finally {
      loadingSettings = false;
    }
  }

  async function loadBackups() {
    loadingBackups = true;
    backupsError = null;
    try {
      backups = await api.backupAutoList();
      backupPage = 1;
    } catch (err) {
      backupsError = extractErrorMessage(err);
    } finally {
      loadingBackups = false;
    }
  }

  async function reloadAllAfterRestore() {
    await Promise.all([loadSettings(), loadBackups(), googleBackupCard?.refresh()]);
  }

  async function handleCloudRestored(info: BackupInfo, sourceName: string) {
    await Promise.all([loadSettings(), loadBackups()]);
    lastBackupAction = {
      label: `Dipulihkan dari Google Drive (${sourceName})`,
      info,
    };
  }

  async function handleSaveSettings(e: SubmitEvent) {
    e.preventDefault();
    if (savingSettings || anyBackupBusy) return;
    const trimmedName = storeName.trim();
    if (!trimmedName) {
      formError = "Nama toko wajib diisi.";
      storeNameInputEl?.focus();
      return;
    }

    formError = null;
    savingSettings = true;
    try {
      const saved = await api.settingsSave({
        storeName: trimmedName,
        storeAddress: storeAddress.trim(),
        storePhone: storePhone.trim(),
      });
      settingsStore.set(saved);
      syncFormFromSettings(saved);
      toast.success("Pengaturan toko disimpan", saved.storeName);
    } catch (err) {
      const msg = extractErrorMessage(err);
      formError = msg;
      toast.error("Gagal menyimpan pengaturan", msg);
    } finally {
      savingSettings = false;
    }
  }

  async function handleExportDialog() {
    exporting = true;
    try {
      const info = await api.backupExportDialog();
      if (!info) {
        toast.info("Ekspor cadangan dibatalkan.");
        return;
      }
      lastBackupAction = { label: "Diekspor ke file", info };
      toast.success(
        "Cadangan berhasil diekspor",
        `${info.path} (${formatBytes(info.sizeBytes)})`,
      );
    } catch (err) {
      toast.error("Gagal mengekspor cadangan", extractErrorMessage(err));
    } finally {
      exporting = false;
    }
  }

  async function handleConfirmImport() {
    importing = true;
    try {
      const info = await api.backupImportDialog();
      confirmImportOpen = false;
      if (!info) {
        toast.info("Pemulihan dari file dibatalkan.");
        return;
      }
      await reloadAllAfterRestore();
      lastBackupAction = { label: "Dipulihkan dari file", info };
      toast.success(
        "Data berhasil dipulihkan dari file",
        `Cadangan pengaman otomatis telah dibuat. (${formatBytes(info.sizeBytes)})`,
      );
    } catch (err) {
      confirmImportOpen = false;
      toast.error("Gagal memulihkan dari file", extractErrorMessage(err));
    } finally {
      importing = false;
    }
  }

  async function handleBackupNow() {
    backingUpNow = true;
    try {
      const created = await api.backupNow();
      await loadBackups();
      toast.success(
        "Cadangan otomatis dibuat",
        `${created.name} (${formatBytes(created.sizeBytes)})`,
      );
    } catch (err) {
      toast.error("Gagal membuat cadangan", extractErrorMessage(err));
    } finally {
      backingUpNow = false;
    }
  }

  async function handleConfirmRestore() {
    if (!restoreTarget) return;
    const targetName = restoreTarget.name;
    restoring = true;
    try {
      const info = await api.backupRestore(targetName);
      restoreTarget = null;
      await reloadAllAfterRestore();
      lastBackupAction = { label: `Dipulihkan dari ${targetName}`, info };
      toast.success(
        "Database berhasil dipulihkan",
        `Data dikembalikan ke ${targetName}. Cadangan pengaman dibuat otomatis.`,
      );
    } catch (err) {
      restoreTarget = null;
      toast.error("Gagal memulihkan cadangan", extractErrorMessage(err));
    } finally {
      restoring = false;
    }
  }

  onMount(() => {
    loadSettings();
    loadBackups();
  });
</script>

<svelte:head>
  <title>{storeDisplayName} — Pengaturan</title>
</svelte:head>

<div class="page-shell pengaturan-page">
  <header class="page-header">
    <div>
      <h1 class="page-title">Pengaturan</h1>
      <p class="page-subtitle">
        Kelola identitas toko, tampilan tema, cadangan lokal, dan cadangan Google Drive.
      </p>
    </div>
    <button
      type="button"
      class="btn btn-secondary tactile-btn"
      onclick={reloadAllAfterRestore}
      disabled={loadingSettings || loadingBackups || anyBackupBusy}
    >
      <Icon name="refresh" size={16} />
      Muat ulang
    </button>
  </header>

  <div class="settings-layout">
    <div class="primary-column">
      <!-- Info Toko -->
      <section class="card section-card" aria-labelledby="store-info-title">
        <div class="section-head">
          <div>
            <h2 id="store-info-title" class="section-title">Info toko</h2>
            <p class="section-desc">
              Ditampilkan pada bilah navigasi dan identitas aplikasi kasir.
            </p>
          </div>
        </div>

        {#if settingsError}
          <ErrorBanner message={settingsError} onretry={loadSettings} />
        {:else if loadingSettings}
          <div class="state-box" role="status">Memuat pengaturan toko…</div>
        {:else}
          <form class="store-form" onsubmit={handleSaveSettings} novalidate>
            <label class="field">
              <span class="field-label">Nama toko</span>
              <input
                bind:this={storeNameInputEl}
                type="text"
                name="storeName"
                autocomplete="organization"
                class="input well-input"
                placeholder="Contoh: Fotocopy Berkah Jaya"
                bind:value={storeName}
                oninput={() => {
                  if (formError) formError = null;
                }}
                disabled={anyBackupBusy}
                aria-invalid={formError ? "true" : undefined}
                aria-describedby={formError ? "store-form-error" : undefined}
                required
              />
              {#if formError}
                <p id="store-form-error" class="inline-error wrap-word" role="alert">{formError}</p>
              {/if}
            </label>

            <label class="field">
              <span class="field-label">
                Alamat toko <span class="label-optional">(opsional)</span>
              </span>
              <textarea
                name="storeAddress"
                autocomplete="street-address"
                class="textarea well-input well-textarea"
                rows={3}
                placeholder="Contoh: Jl. Ahmad Yani No. 45, Bandung"
                bind:value={storeAddress}
                disabled={anyBackupBusy}
              ></textarea>
            </label>

            <label class="field">
              <span class="field-label">
                Telepon / WhatsApp <span class="label-optional">(opsional)</span>
              </span>
              <input
                type="tel"
                name="storePhone"
                autocomplete="tel"
                inputmode="tel"
                class="input well-input"
                placeholder="Contoh: 0812-3456-7890"
                bind:value={storePhone}
                disabled={anyBackupBusy}
              />
            </label>

            <div class="form-actions">
              <button
                type="submit"
                class="btn btn-primary tactile-primary"
                aria-disabled={savingSettings || anyBackupBusy ? "true" : undefined}
              >
                <Icon name="check" size={16} />
                {savingSettings ? "Menyimpan…" : "Simpan info toko"}
              </button>
            </div>
          </form>
        {/if}
      </section>

      <!-- Tampilan / Tema -->
      <ThemeSelectorCard />
    </div>

    <!-- Backup & Pulihkan -->
    <div class="backup-column">
      <section class="card section-card" aria-labelledby="backup-file-title">
        <div class="section-head">
          <div>
            <h2 id="backup-file-title" class="section-title">Backup &amp; pulihkan file</h2>
            <p class="section-desc">
              Simpan salinan database SQLite ke lokasi pilihan Anda atau pulihkan dari file cadangan.
            </p>
          </div>
        </div>

        <div class="file-actions">
          <button
            type="button"
            class="btn btn-secondary tactile-btn-card"
            onclick={handleExportDialog}
            disabled={anyBackupBusy}
          >
            <Icon name="download" size={16} />
            {exporting ? "Menyimpan…" : "Simpan cadangan ke file…"}
          </button>

          <button
            type="button"
            class="btn btn-danger-outline tactile-btn-card"
            onclick={() => (confirmImportOpen = true)}
            disabled={anyBackupBusy}
          >
            <Icon name="upload" size={16} />
            {importing ? "Memulihkan…" : "Pulihkan dari file…"}
          </button>
        </div>

        <p class="safety-note">
          Saat memulihkan dari file, seluruh data saat ini akan diganti dan sistem otomatis membuat
          cadangan pengaman terlebih dahulu.
        </p>

        {#if lastBackupAction}
          <div class="last-action-box" role="status">
            <div class="last-action-title">{lastBackupAction.label}</div>
            <div class="last-action-path mono wrap-anywhere">{lastBackupAction.info.path}</div>
            <div class="last-action-meta tabular">
              {formatBytes(lastBackupAction.info.sizeBytes)} • {formatDateTime(lastBackupAction.info.createdAt)}
            </div>
          </div>
        {/if}
      </section>

      <section class="section-block" aria-labelledby="auto-backup-title">
        <div class="section-head outside-head">
          <div class="head-text">
            <div class="title-row">
              <h2 id="auto-backup-title" class="section-title">Cadangan otomatis</h2>
              <span class="badge tactile-badge badge-neutral-surface tabular">{backups.length}</span>
            </div>
            <p class="section-desc">
              Aplikasi menyimpan hingga 14 cadangan otomatis terbaru di folder data lokal.
            </p>
          </div>
          <button
            type="button"
            class="btn btn-secondary tactile-btn"
            onclick={handleBackupNow}
            disabled={anyBackupBusy || loadingBackups}
          >
            <Icon name="database" size={16} />
            {backingUpNow ? "Mencadangkan…" : "Cadangkan sekarang"}
          </button>
        </div>

        {#if backupsError}
          <ErrorBanner message={backupsError} onretry={loadBackups} />
        {:else if loadingBackups}
          <div class="table-wrap" aria-busy="true" aria-label="Memuat daftar cadangan otomatis">
            <table class="table backup-table">
              <thead>
                <tr>
                  <th>Nama file</th>
                  <th class="col-desktop">Waktu dibuat</th>
                  <th class="col-desktop">Ukuran</th>
                  <th>Aksi</th>
                </tr>
              </thead>
              <tbody>
                {#each [1, 2, 3] as idx (idx)}
                  <tr>
                    <td><span class="skeleton-bar w-name"></span></td>
                    <td class="col-desktop"><span class="skeleton-bar w-time"></span></td>
                    <td class="col-desktop"><span class="skeleton-bar w-sm"></span></td>
                    <td><span class="skeleton-bar w-sm"></span></td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if backups.length === 0}
          <EmptyState
            title="Belum ada cadangan otomatis"
            description="Pilih &quot;Cadangkan sekarang&quot; untuk membuat salinan database lokal pertama."
          >
            {#snippet action()}
              <button
                type="button"
                class="btn btn-secondary tactile-btn"
                onclick={handleBackupNow}
                disabled={anyBackupBusy}
              >
                <Icon name="database" size={16} />
                Cadangkan sekarang
              </button>
            {/snippet}
          </EmptyState>
        {:else}
          <div class="table-wrap" role="region" aria-label="Daftar cadangan otomatis">
            <table class="table backup-table">
              <thead>
                <tr>
                  <th>Nama file</th>
                  <th class="col-desktop">Waktu dibuat</th>
                  <th class="col-desktop">Ukuran</th>
                  <th class="action-col">Aksi</th>
                </tr>
              </thead>
              <tbody>
                {#each pagedBackups as backup, i (`${backup.name}:${i}`)}
                  <tr>
                    <td class="name-cell">
                      <span class="backup-name cell-truncate" title={backup.name}>
                        {backup.name}
                      </span>
                      <div class="backup-mobile-meta tabular">
                        <span>{formatDateTime(backup.createdAt)}</span>
                        <span aria-hidden="true">•</span>
                        <span>{formatBytes(backup.sizeBytes)}</span>
                      </div>
                    </td>
                    <td class="time-cell tabular col-desktop">{formatDateTime(backup.createdAt)}</td>
                    <td class="tabular col-desktop">{formatBytes(backup.sizeBytes)}</td>
                    <td class="action-col">
                      <button
                        type="button"
                        class="row-pill-btn"
                        aria-label={`Pulihkan cadangan ${backup.name}`}
                        onclick={() => (restoreTarget = backup)}
                        disabled={anyBackupBusy}
                      >
                        Pulihkan
                      </button>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>

          {#if backupTotalPages > 1}
            <nav class="table-pager" aria-label="Navigasi halaman cadangan otomatis">
              <span class="pager-count tabular">
                Menampilkan {backupStart}–{backupEnd} dari {backups.length}
              </span>
              <div class="pager-actions">
                <button
                  type="button"
                  class="btn btn-secondary tactile-btn"
                  disabled={backupPage <= 1}
                  onclick={() => (backupPage = Math.max(1, backupPage - 1))}
                >
                  Sebelumnya
                </button>
                <button
                  type="button"
                  class="btn btn-secondary tactile-btn"
                  disabled={backupPage >= backupTotalPages}
                  onclick={() => (backupPage = Math.min(backupTotalPages, backupPage + 1))}
                >
                  Berikutnya
                </button>
              </div>
            </nav>
          {/if}
        {/if}
      </section>

      <GoogleDriveBackupCard
        bind:this={googleBackupCard}
        externalBusy={exporting || backingUpNow || importing || restoring}
        onbusychange={(busy) => (cloudBusy = busy)}
        onrestored={handleCloudRestored}
      />
    </div>
  </div>
</div>

<ConfirmDialog
  open={confirmImportOpen}
  title="Pulihkan data dari file?"
  message="Seluruh data transaksi, layanan, stok, dan pengaturan saat ini akan diganti dengan data dari file cadangan yang dipilih. Sistem akan membuat cadangan pengaman dari database saat ini secara otomatis sebelum menimpa data."
  confirmLabel="Pilih file & pulihkan"
  danger={true}
  busy={importing}
  onconfirm={handleConfirmImport}
  oncancel={() => {
    if (!importing) confirmImportOpen = false;
  }}
/>

<ConfirmDialog
  open={restoreTarget !== null}
  title="Pulihkan dari cadangan otomatis?"
  message={restoreTarget
    ? `Seluruh data saat ini akan diganti dengan cadangan "${restoreTarget.name}" (${formatDateTime(restoreTarget.createdAt)}). Cadangan pengaman dari data saat ini akan dibuat otomatis sebelum pemulihan.`
    : ""}
  confirmLabel="Pulihkan data"
  danger={true}
  busy={restoring}
  onconfirm={handleConfirmRestore}
  oncancel={() => {
    if (!restoring) restoreTarget = null;
  }}
/>

<style>
  .pengaturan-page {
    --pengaturan-hairline: 0.5px;
    --pengaturan-line: var(--border);
    --pengaturan-well: var(--bg-app);
    --pengaturan-well-focus: var(--bg-hover);
    --pengaturan-focus-ring: var(--focus-ring, var(--text-muted));
    --pengaturan-control-h: 36px;
    --pengaturan-row-h: 38px;
    --pengaturan-text-field: var(--text-sm);
    --pengaturan-btn-page-bg: var(--bg-surface);
    --pengaturan-btn-page-hover: var(--bg-subtle);
    --pengaturan-btn-card-bg: var(--bg-surface);
    --pengaturan-btn-card-hover: var(--bg-subtle);
    --pengaturan-shadow-button:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --pengaturan-shadow-primary: 0 0 0 1px var(--bg-surface);
    --pengaturan-shadow-card:
      0 0 0 1px color-mix(in srgb, var(--text-primary) 7%, transparent),
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 3px 4px -2px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --pengaturan-shadow-table:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent);

    max-width: 1200px;
    gap: var(--space-6);
    padding: var(--space-6) var(--space-5) var(--space-8);
  }

  :global(:root[data-theme="gelap"]) .pengaturan-page,
  :global(:root[data-theme="malam"]) .pengaturan-page {
    --pengaturan-well: var(--bg-subtle);
    --pengaturan-well-focus: var(--bg-hover);
    --pengaturan-btn-page-bg: var(--bg-subtle);
    --pengaturan-btn-page-hover: var(--bg-hover);
    --pengaturan-btn-card-bg: var(--bg-hover);
    --pengaturan-btn-card-hover: var(--bg-active);
    --pengaturan-shadow-button:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm);
    --pengaturan-shadow-primary:
      0 0 0 0.5px var(--accent-solid),
      var(--shadow-sm);
    --pengaturan-shadow-card:
      0 0 0 0.5px var(--border-strong),
      var(--shadow-sm),
      0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
    --pengaturan-shadow-table: var(--shadow-sm);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .pengaturan-page {
      --pengaturan-well: var(--bg-subtle);
      --pengaturan-well-focus: var(--bg-hover);
      --pengaturan-btn-page-bg: var(--bg-subtle);
      --pengaturan-btn-page-hover: var(--bg-hover);
      --pengaturan-btn-card-bg: var(--bg-hover);
      --pengaturan-btn-card-hover: var(--bg-active);
      --pengaturan-shadow-button:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm);
      --pengaturan-shadow-primary:
        0 0 0 0.5px var(--accent-solid),
        var(--shadow-sm);
      --pengaturan-shadow-card:
        0 0 0 0.5px var(--border-strong),
        var(--shadow-sm),
        0 3px 4px -2px color-mix(in srgb, var(--bg-app) 85%, transparent);
      --pengaturan-shadow-table: var(--shadow-sm);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .pengaturan-page {
      --pengaturan-control-h: 44px;
      --pengaturan-row-h: 44px;
      padding: var(--space-5);
      gap: var(--space-4);
    }
  }

  @media (pointer: coarse), screen and (max-width: 47.99rem) {
    .pengaturan-page {
      --pengaturan-text-field: 16px;
    }
  }

  @keyframes pengaturan-enter {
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
    .pengaturan-page {
      animation: pengaturan-enter 240ms var(--ease-out);
    }
  }

  .pengaturan-page .page-title {
    font-size: var(--text-xl);
    line-height: 28px;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
  }

  .pengaturan-page .page-subtitle {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-top: 4px;
  }

  .settings-layout {
    display: grid;
    grid-template-columns: minmax(280px, 400px) minmax(0, 1fr);
    gap: var(--space-5);
    align-items: start;
  }

  .primary-column,
  .backup-column {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    min-width: 0;
  }

  .pengaturan-page .card {
    border: none;
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--pengaturan-shadow-card);
  }

  .section-card {
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .section-block {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-width: 0;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .outside-head {
    padding: 0 2px;
  }

  .head-text {
    min-width: 0;
    flex: 1 1 200px;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }

  .section-title {
    font-size: var(--text-base);
    line-height: 24px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .section-desc {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .tactile-badge {
    height: 20px;
    padding: 0 8px;
    border: none;
    border-radius: var(--radius-full);
    font-size: var(--text-xs);
    line-height: 20px;
    font-weight: 500;
  }

  .badge-neutral-surface {
    background: var(--pengaturan-btn-page-bg);
    color: var(--text-secondary);
    box-shadow: var(--pengaturan-shadow-button);
  }

  .tactile-btn,
  .tactile-btn-card,
  .tactile-primary {
    min-height: var(--pengaturan-control-h);
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-sm);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    letter-spacing: -0.01em;
    transition:
      background-color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .tactile-btn,
  .tactile-btn-card {
    box-shadow: var(--pengaturan-shadow-button);
  }

  .tactile-btn {
    background: var(--pengaturan-btn-page-bg);
    color: var(--text-primary);
  }

  .tactile-btn-card {
    background: var(--pengaturan-btn-card-bg);
    color: var(--text-primary);
  }

  .tactile-btn-card.btn-danger-outline {
    color: var(--danger);
  }

  .tactile-primary {
    padding: 0 14px;
    background: var(--accent-solid);
    color: var(--accent-contrast);
    box-shadow: var(--pengaturan-shadow-primary);
  }

  @media (hover: hover) and (pointer: fine) {
    .tactile-btn:hover:not(:disabled) {
      background: var(--pengaturan-btn-page-hover);
    }

    .tactile-btn-card:hover:not(:disabled) {
      background: var(--pengaturan-btn-card-hover);
    }

    .tactile-btn-card.btn-danger-outline:hover:not(:disabled) {
      background: var(--danger-soft);
    }

    .tactile-primary:hover:not(:disabled):not([aria-disabled="true"]) {
      background: var(--accent-solid-hover);
    }
  }

  .tactile-btn:active:not(:disabled),
  .tactile-btn-card:active:not(:disabled),
  .tactile-primary:active:not(:disabled):not([aria-disabled="true"]) {
    transform: scale(0.97);
  }

  .tactile-btn:focus-visible,
  .tactile-btn-card:focus-visible,
  .tactile-primary:focus-visible {
    outline: 2px solid var(--pengaturan-focus-ring);
    outline-offset: 2px;
  }

  .store-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .store-form .field {
    gap: 6px;
  }

  .store-form .field-label {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .label-optional {
    color: var(--text-muted);
    font-weight: 500;
  }

  .well-input {
    min-height: var(--pengaturan-control-h);
    padding: 8px var(--space-3);
    border: none;
    border-radius: var(--radius-sm);
    background: var(--pengaturan-well);
    color: var(--text-primary);
    font-size: var(--pengaturan-text-field);
    line-height: 20px;
    font-weight: 500;
    transition:
      background-color 150ms var(--ease-out),
      box-shadow 150ms var(--ease-out);
  }

  .well-textarea {
    min-height: 84px;
    resize: vertical;
  }

  .well-input:focus {
    background: var(--pengaturan-well-focus);
    outline: none;
    box-shadow: 0 0 0 2px var(--pengaturan-focus-ring);
  }

  .well-input[aria-invalid="true"] {
    box-shadow: 0 0 0 1px var(--danger);
  }

  .well-input[aria-invalid="true"]:focus {
    box-shadow: 0 0 0 2px var(--pengaturan-focus-ring);
  }

  .wrap-word {
    overflow-wrap: break-word;
    word-break: normal;
  }

  .inline-error {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--danger);
    font-weight: 500;
    margin-top: 2px;
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    padding-top: var(--space-1);
  }

  .form-actions :global([aria-disabled="true"]) {
    opacity: 0.6;
    cursor: not-allowed;
  }

  :global(:root[data-theme="gelap"]) .form-actions :global(.tactile-primary[aria-disabled="true"]),
  :global(:root[data-theme="malam"]) .form-actions :global(.tactile-primary[aria-disabled="true"]) {
    opacity: 1;
    background: var(--pengaturan-well);
    color: var(--text-muted);
    box-shadow: none;
  }

  .file-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .safety-note {
    font-size: var(--text-xs);
    line-height: 18px;
    color: var(--text-secondary);
  }

  .last-action-box {
    padding: var(--space-3);
    border-radius: var(--radius-sm);
    background: var(--success-soft);
    border: var(--pengaturan-hairline) solid var(--success-border);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .last-action-title {
    font-size: var(--text-xs);
    line-height: 16px;
    font-weight: 600;
    color: var(--success);
  }

  .last-action-path {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-primary);
  }

  .last-action-meta {
    font-size: var(--text-xs);
    line-height: 16px;
    color: var(--text-secondary);
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
    line-height: 20px;
  }

  .pengaturan-page .table-wrap {
    border: var(--pengaturan-hairline) solid var(--pengaturan-line);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    box-shadow: var(--pengaturan-shadow-table);
  }

  .backup-table th {
    height: var(--pengaturan-row-h);
    padding: 9px 12px;
    background: var(--bg-surface);
    color: var(--text-primary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    text-align: left;
    border-bottom: var(--pengaturan-hairline) solid var(--pengaturan-line);
  }

  .backup-table td {
    height: var(--pengaturan-row-h);
    padding: 7px 12px;
    color: var(--text-secondary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    text-align: left;
    vertical-align: middle;
    border-bottom: var(--pengaturan-hairline) solid var(--pengaturan-line);
  }

  .backup-table th + th,
  .backup-table td + td {
    border-left: var(--pengaturan-hairline) solid var(--pengaturan-line);
  }

  .backup-table tbody tr:last-child td {
    border-bottom: none;
  }

  .name-cell {
    min-width: 0;
  }

  .backup-name {
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    color: var(--text-primary);
  }

  .cell-truncate {
    display: inline-block;
    max-width: 24ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: bottom;
  }

  .backup-mobile-meta {
    display: none;
  }

  .time-cell,
  .backup-table td:nth-child(3) {
    white-space: nowrap;
  }

  .action-col {
    white-space: nowrap;
    width: 1%;
  }

  .row-pill-btn {
    height: 28px;
    padding: 0 12px;
    border: none;
    border-radius: var(--radius-full);
    background: var(--pengaturan-btn-card-bg);
    color: var(--text-primary);
    font-size: var(--text-sm);
    line-height: 20px;
    font-weight: 500;
    letter-spacing: -0.01em;
    box-shadow: var(--pengaturan-shadow-button);
    transition:
      background-color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  @media (hover: hover) and (pointer: fine) {
    .row-pill-btn:hover:not(:disabled) {
      background: var(--pengaturan-btn-card-hover);
    }
  }

  .row-pill-btn:active:not(:disabled) {
    transform: scale(0.97);
  }

  .row-pill-btn:focus-visible {
    outline: 2px solid var(--pengaturan-focus-ring);
    outline-offset: 2px;
  }

  .row-pill-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .skeleton-bar {
    display: inline-block;
    height: 12px;
    border-radius: var(--radius-sm);
    background: var(--pengaturan-well);
  }

  .skeleton-bar.w-name { width: 150px; }
  .skeleton-bar.w-time { width: 100px; }
  .skeleton-bar.w-sm { width: 56px; }

  @media (prefers-reduced-motion: no-preference) {
    .skeleton-bar {
      animation: pengaturan-pulse 1.2s ease-in-out infinite alternate;
    }
  }

  @keyframes pengaturan-pulse {
    from { opacity: 0.55; }
    to { opacity: 1; }
  }

  .table-pager {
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

  @media (max-width: 1140px) {
    .settings-layout {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 600px) {
    .pengaturan-page .page-header .tactile-btn,
    .outside-head .tactile-btn {
      width: 100%;
    }

    .section-card {
      padding: var(--space-4);
    }

    .file-actions :global(.btn) {
      white-space: normal;
      text-align: center;
      width: 100%;
    }

    .form-actions :global(.btn) {
      width: 100%;
    }

    .col-desktop {
      display: none;
    }

    .name-cell {
      min-width: 0;
    }

    .cell-truncate {
      max-width: 18ch;
    }

    .backup-mobile-meta {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;
      margin-top: 4px;
      font-size: var(--text-xs);
      line-height: 16px;
      color: var(--text-secondary);
    }

    .row-pill-btn {
      height: 36px;
      position: relative;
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
