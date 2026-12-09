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
  let backups = $state<BackupFile[]>([]);
  let loadingBackups = $state(true);
  let backupsError = $state<string | null>(null);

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

<div class="page-shell">
  <header class="page-header">
    <div>
      <h1 class="page-title">Pengaturan</h1>
      <p class="page-subtitle">
        Kelola identitas toko, tampilan tema, cadangan lokal, dan cadangan Google Drive
      </p>
    </div>
    <button
      type="button"
      class="btn btn-secondary btn-sm"
      onclick={reloadAllAfterRestore}
      disabled={loadingSettings || loadingBackups || anyBackupBusy}
    >
      <Icon name="refresh" size={14} />
      Muat Ulang
    </button>
  </header>

  <div class="settings-layout">
    <div class="primary-column">
      <!-- Info Toko -->
      <section class="card section-card" aria-labelledby="store-info-title">
      <div class="section-head">
        <div>
          <h2 id="store-info-title" class="section-title">Info Toko</h2>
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
          <p class="required-legend">
            <span class="req" aria-hidden="true">*</span> Wajib diisi
          </p>

          <label class="field">
            <span class="field-label">Nama Toko <span class="req" aria-hidden="true">*</span></span>
            <input
              bind:this={storeNameInputEl}
              type="text"
              name="storeName"
              autocomplete="organization"
              class="input"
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
          </label>

          <label class="field">
            <span class="field-label">Alamat Toko</span>
            <textarea
              name="storeAddress"
              autocomplete="street-address"
              class="textarea"
              rows={3}
              placeholder="Contoh: Jl. Ahmad Yani No. 45, Bandung"
              bind:value={storeAddress}
              disabled={anyBackupBusy}
            ></textarea>
          </label>

          <label class="field">
            <span class="field-label">Telepon / WhatsApp</span>
            <input
              type="tel"
              name="storePhone"
              autocomplete="tel"
              inputmode="tel"
              class="input"
              placeholder="Contoh: 0812-3456-7890"
              bind:value={storePhone}
              disabled={anyBackupBusy}
            />
          </label>

          {#if formError}
            <p id="store-form-error" class="inline-error wrap-word" role="alert">{formError}</p>
          {/if}

          <div class="form-actions">
            <button
              type="submit"
              class="btn btn-primary"
              aria-disabled={savingSettings || anyBackupBusy ? "true" : undefined}
            >
              <Icon name="check" size={16} />
              {savingSettings ? "Menyimpan…" : "Simpan Info Toko"}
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
            <h2 id="backup-file-title" class="section-title">Backup &amp; Pulihkan File</h2>
            <p class="section-desc">
              Simpan salinan database SQLite ke lokasi pilihan Anda atau pulihkan dari file cadangan.
            </p>
          </div>
        </div>

        <div class="file-actions">
          <button
            type="button"
            class="btn btn-primary"
            onclick={handleExportDialog}
            disabled={anyBackupBusy}
          >
            <Icon name="download" size={16} />
            {exporting ? "Menyimpan…" : "Simpan Cadangan ke File…"}
          </button>

          <button
            type="button"
            class="btn btn-danger-outline"
            onclick={() => (confirmImportOpen = true)}
            disabled={anyBackupBusy}
          >
            <Icon name="upload" size={16} />
            {importing ? "Memulihkan…" : "Pulihkan dari File…"}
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

      <section class="card section-card" aria-labelledby="auto-backup-title">
        <div class="section-head">
          <div class="head-text">
            <div class="title-row">
              <h2 id="auto-backup-title" class="section-title">Cadangan Otomatis</h2>
              <span class="badge badge-neutral tabular">{backups.length}</span>
            </div>
            <p class="section-desc">
              Aplikasi menyimpan hingga 14 cadangan otomatis terbaru di folder data lokal.
            </p>
          </div>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            onclick={handleBackupNow}
            disabled={anyBackupBusy || loadingBackups}
          >
            <Icon name="database" size={14} />
            {backingUpNow ? "Mencadangkan…" : "Cadangkan Sekarang"}
          </button>
        </div>

        {#if backupsError}
          <ErrorBanner message={backupsError} onretry={loadBackups} />
        {:else if loadingBackups}
          <div class="state-box" role="status">Memuat daftar cadangan otomatis…</div>
        {:else if backups.length === 0}
          <EmptyState
            title="Belum ada cadangan otomatis"
            description="Pilih 'Cadangkan Sekarang' untuk membuat salinan database lokal pertama Anda."
          >
            {#snippet action()}
              <button
                type="button"
                class="btn btn-primary btn-sm"
                onclick={handleBackupNow}
                disabled={anyBackupBusy}
              >
                <Icon name="database" size={14} />
                Cadangkan Sekarang
              </button>
            {/snippet}
          </EmptyState>
        {:else}
          <div class="table-wrap backup-table-wrap" role="region" aria-label="Daftar cadangan otomatis">
            <table class="table">
              <thead>
                <tr>
                  <th>Nama File</th>
                  <th class="col-desktop">Waktu Dibuat</th>
                  <th class="num-col col-desktop">Ukuran</th>
                  <th class="action-col">Aksi</th>
                </tr>
              </thead>
              <tbody>
                {#each backups as backup, i (`${backup.name}:${i}`)}
                  <tr>
                    <td class="name-cell">
                      <span class="mono backup-name wrap-anywhere">
                        {backup.name}
                      </span>
                      <div class="backup-mobile-meta tabular">
                        <span>{formatDateTime(backup.createdAt)}</span>
                        <span aria-hidden="true">•</span>
                        <span>{formatBytes(backup.sizeBytes)}</span>
                      </div>
                    </td>
                    <td class="time-cell tabular col-desktop">{formatDateTime(backup.createdAt)}</td>
                    <td class="num-col col-desktop">{formatBytes(backup.sizeBytes)}</td>
                    <td class="action-col">
                      <button
                        type="button"
                        class="btn btn-secondary btn-sm"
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
  title="Pulihkan Data dari File?"
  message="Seluruh data transaksi, layanan, stok, dan pengaturan saat ini akan diganti dengan data dari file cadangan yang dipilih. Sistem akan membuat cadangan pengaman dari database saat ini secara otomatis sebelum menimpa data."
  confirmLabel="Pilih File & Pulihkan"
  danger={true}
  busy={importing}
  onconfirm={handleConfirmImport}
  oncancel={() => {
    if (!importing) confirmImportOpen = false;
  }}
/>

<ConfirmDialog
  open={restoreTarget !== null}
  title="Pulihkan dari Cadangan Otomatis?"
  message={restoreTarget
    ? `Seluruh data saat ini akan diganti dengan cadangan "${restoreTarget.name}" (${formatDateTime(restoreTarget.createdAt)}). Cadangan pengaman dari data saat ini akan dibuat otomatis sebelum pemulihan.`
    : ""}
  confirmLabel="Pulihkan Data"
  danger={true}
  busy={restoring}
  onconfirm={handleConfirmRestore}
  oncancel={() => {
    if (!restoring) restoreTarget = null;
  }}
/>

<style>
  .settings-layout {
    display: grid;
    grid-template-columns: minmax(300px, 420px) minmax(0, 1fr);
    gap: var(--space-4);
    align-items: start;
  }

  .primary-column,
  .backup-column {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .section-card {
    padding: var(--space-5);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .section-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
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
    font-weight: 700;
    color: var(--text-primary);
  }

  .section-desc {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    margin-top: 3px;
    line-height: 1.45;
  }

  .store-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .required-legend {
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .req {
    color: var(--danger);
  }

  .wrap-word {
    overflow-wrap: break-word;
    word-break: normal;
  }

  .inline-error {
    font-size: var(--text-xs);
    color: var(--danger);
    font-weight: 600;
  }

  .form-actions {
    display: flex;
    justify-content: flex-end;
    padding-top: var(--space-1);
  }

  .form-actions :global([aria-disabled="true"]) {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .file-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .safety-note {
    font-size: var(--text-xs);
    color: var(--text-muted);
    line-height: 1.45;
  }

  .last-action-box {
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--success-soft);
    border: 1px solid var(--success-border);
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .last-action-title {
    font-size: var(--text-xs);
    font-weight: 700;
    color: var(--success);
  }

  .last-action-path {
    font-size: var(--text-xs);
    color: var(--text-primary);
  }

  .last-action-meta {
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .backup-table-wrap {
    max-height: 460px;
    overflow: auto;
    overscroll-behavior: contain;
  }

  .name-cell {
    min-width: 140px;
    max-width: 340px;
  }

  .backup-name {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-primary);
  }

  .backup-mobile-meta {
    display: none;
  }

  .time-cell {
    white-space: nowrap;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .action-col {
    text-align: right;
    white-space: nowrap;
    width: 1%;
  }

  @media (max-width: 1140px) {
    .settings-layout {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 520px) {
    .section-card {
      padding: var(--space-4);
    }

    .file-actions :global(.btn) {
      white-space: normal;
      text-align: center;
      width: 100%;
    }

    .col-desktop {
      display: none;
    }

    .name-cell {
      min-width: 0;
    }

    .backup-mobile-meta {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 6px;
      margin-top: 4px;
      font-size: var(--text-xs);
      color: var(--text-secondary);
    }
  }
</style>
