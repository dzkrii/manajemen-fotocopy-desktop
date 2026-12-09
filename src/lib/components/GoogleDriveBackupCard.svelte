<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { BackupInfo, CloudBackup, GoogleStatus } from "$lib/types";
  import {
    extractErrorMessage,
    formatBytes,
    formatDateTime,
    formatRelativeTime,
  } from "$lib/utils/format";
  import { toast } from "$lib/stores/toast.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ConfirmDialog from "$lib/components/ConfirmDialog.svelte";
  import EmptyState from "$lib/components/EmptyState.svelte";
  import ErrorBanner from "$lib/components/ErrorBanner.svelte";

  interface Props {
    externalBusy?: boolean;
    onbusychange?: (busy: boolean) => void;
    onrestored?: (info: BackupInfo, sourceName: string) => Promise<void> | void;
  }

  let { externalBusy = false, onbusychange, onrestored }: Props = $props();

  let status = $state<GoogleStatus | null>(null);
  let loadingStatus = $state(true);
  let statusError = $state<string | null>(null);

  let cloudBackups = $state<CloudBackup[]>([]);
  let loadingList = $state(false);
  let listError = $state<string | null>(null);

  // Sign-in state: UI waiting banner can be dismissed ("Batal") without freezing page
  let signInInFlight = $state(false);
  let signInWaiting = $state(false);
  let signInError = $state<string | null>(null);

  let signingOut = $state(false);
  let togglingAutoBackup = $state(false);
  let backingUpNow = $state(false);
  let restoreTarget = $state<CloudBackup | null>(null);
  let restoring = $state(false);
  let deleteTarget = $state<CloudBackup | null>(null);
  let deleting = $state(false);

  let liveMessage = $state("");

  const cloudDbBusy = $derived(backingUpNow || restoring);
  const anyCloudActionBusy = $derived(
    externalBusy || signingOut || togglingAutoBackup || backingUpNow || restoring || deleting,
  );

  $effect(() => {
    onbusychange?.(cloudDbBusy);
  });

  function announce(msg: string) {
    liveMessage = "";
    queueMicrotask(() => {
      liveMessage = msg;
    });
  }

  function formatFriendlySignInError(err: unknown): string {
    const raw = extractErrorMessage(err);
    const lower = raw.toLowerCase();
    if (lower.includes("habis") || lower.includes("timeout")) {
      return "Waktu masuk habis. Tekan Masuk dengan Google untuk mencoba lagi.";
    }
    if (
      lower.includes("dibatalkan") ||
      lower.includes("ditolak") ||
      lower.includes("denied") ||
      lower.includes("cancel")
    ) {
      return "Masuk dibatalkan. Akses Google Drive tidak diberikan.";
    }
    return raw;
  }

  async function loadCloudBackups() {
    if (!status?.configured || !status?.signedIn) {
      cloudBackups = [];
      listError = null;
      return;
    }
    loadingList = true;
    listError = null;
    try {
      cloudBackups = await api.cloudBackupList();
    } catch (err) {
      listError = extractErrorMessage(err);
    } finally {
      loadingList = false;
    }
  }

  export async function refresh() {
    loadingStatus = true;
    statusError = null;
    try {
      const next = await api.googleStatus();
      status = next;
      if (next.configured && next.signedIn) {
        await loadCloudBackups();
      } else {
        cloudBackups = [];
        listError = null;
      }
    } catch (err) {
      statusError = extractErrorMessage(err);
    } finally {
      loadingStatus = false;
    }
  }

  async function handleSignIn() {
    signInError = null;
    if (signInInFlight) {
      signInWaiting = true;
      announce("Menunggu persetujuan di browser.");
      return;
    }

    signInInFlight = true;
    signInWaiting = true;
    announce("Membuka browser untuk masuk dengan Google. Menunggu persetujuan di browser.");

    try {
      const next = await api.googleSignIn();
      status = next;
      signInWaiting = false;
      signInError = null;
      await loadCloudBackups();
      announce(`Berhasil masuk sebagai ${next.email ?? "akun Google"}.`);
      toast.success("Berhasil masuk ke Google Drive", next.email ?? undefined);
    } catch (err) {
      const wasWaiting = signInWaiting;
      signInWaiting = false;
      if (wasWaiting) {
        const msg = formatFriendlySignInError(err);
        signInError = msg;
        announce(`Gagal masuk dengan Google: ${msg}`);
      }
    } finally {
      signInInFlight = false;
    }
  }

  function handleDismissSignInWait() {
    signInWaiting = false;
    announce("Tampilan menunggu masuk ditutup.");
  }

  async function handleSignOut() {
    if (anyCloudActionBusy) return;
    signingOut = true;
    announce("Keluar dari akun Google Drive...");
    try {
      const next = await api.googleSignOut();
      status = next;
      cloudBackups = [];
      listError = null;
      signInError = null;
      announce("Berhasil keluar dari akun Google Drive.");
      toast.info("Keluar dari Google Drive");
    } catch (err) {
      const msg = extractErrorMessage(err);
      toast.error("Gagal keluar dari Google Drive", msg);
    } finally {
      signingOut = false;
    }
  }

  async function handleToggleAutoBackup() {
    if (!status || anyCloudActionBusy) return;
    const nextEnabled = !status.autoBackup;
    togglingAutoBackup = true;
    announce(
      nextEnabled
        ? "Mengaktifkan cadangan otomatis harian..."
        : "Menonaktifkan cadangan otomatis harian...",
    );
    try {
      const updated = await api.googleSetAutoBackup(nextEnabled);
      status = updated;
      announce(
        updated.autoBackup
          ? "Cadangan otomatis tiap hari aktif."
          : "Cadangan otomatis tiap hari nonaktif.",
      );
      toast.success(
        updated.autoBackup
          ? "Cadangan otomatis harian diaktifkan"
          : "Cadangan otomatis harian dimatikan",
      );
    } catch (err) {
      toast.error("Gagal mengubah pengaturan cadangan otomatis", extractErrorMessage(err));
    } finally {
      togglingAutoBackup = false;
    }
  }

  async function handleBackupNow() {
    if (anyCloudActionBusy) return;
    backingUpNow = true;
    announce("Sedang mencadangkan data ke Google Drive...");
    try {
      const created = await api.cloudBackupNow();
      const [nextStatus] = await Promise.all([api.googleStatus(), loadCloudBackups()]);
      status = nextStatus;
      announce(`Cadangan ke Google Drive selesai: ${created.name}.`);
      toast.success(
        "Cadangan diunggah ke Google Drive",
        `${created.name} (${formatBytes(created.sizeBytes)})`,
      );
    } catch (err) {
      const msg = extractErrorMessage(err);
      announce(`Gagal mencadangkan ke Google Drive: ${msg}`);
      toast.error("Gagal mencadangkan ke Google Drive", msg);
    } finally {
      backingUpNow = false;
    }
  }

  async function handleConfirmRestore() {
    if (!restoreTarget || restoring) return;
    const target = restoreTarget;
    restoring = true;
    announce(`Memulihkan data dari Google Drive (${target.name})...`);
    try {
      const info = await api.cloudBackupRestore(target.id);
      restoreTarget = null;
      await onrestored?.(info, target.name);
      await refresh();
      announce(`Data berhasil dipulihkan dari ${target.name}.`);
      toast.success(
        "Data berhasil dipulihkan dari Google Drive",
        `Data dikembalikan ke ${target.name}. Cadangan pengaman lokal dibuat otomatis.`,
      );
    } catch (err) {
      restoreTarget = null;
      const msg = extractErrorMessage(err);
      announce(`Gagal memulihkan data: ${msg}`);
      toast.error("Gagal memulihkan dari Google Drive", msg);
    } finally {
      restoring = false;
    }
  }

  async function handleConfirmDelete() {
    if (!deleteTarget || deleting) return;
    const target = deleteTarget;
    deleting = true;
    announce(`Menghapus cadangan ${target.name} dari Google Drive...`);
    try {
      await api.cloudBackupDelete(target.id);
      deleteTarget = null;
      await loadCloudBackups();
      announce(`Cadangan ${target.name} dihapus dari Google Drive.`);
      toast.success("Cadangan di Google Drive dihapus", target.name);
    } catch (err) {
      deleteTarget = null;
      const msg = extractErrorMessage(err);
      announce(`Gagal menghapus cadangan: ${msg}`);
      toast.error("Gagal menghapus cadangan", msg);
    } finally {
      deleting = false;
    }
  }

  onMount(() => {
    refresh();
  });
</script>

<section class="card section-card" aria-labelledby="google-drive-title">
  <div class="sr-only" aria-live="polite" aria-atomic="true">
    {liveMessage}
  </div>

  <div class="section-head">
    <div class="head-text">
      <div class="title-row">
        <h2 id="google-drive-title" class="section-title">Cadangan Google Drive</h2>
        {#if status && !status.configured}
          <span class="badge badge-neutral">Belum aktif</span>
        {:else if status?.configured && status.signedIn}
          <span class="badge badge-neutral tabular">{cloudBackups.length}</span>
        {/if}
      </div>
      <p class="section-desc">
        {#if status?.configured && status.signedIn}
          Menyimpan hingga 14 cadangan terbaru di folder khusus aplikasi pada Google Drive Anda.
        {:else}
          Cadangkan data toko ke Google Drive Anda secara otomatis; hanya aplikasi ini yang bisa
          melihat berkasnya.
        {/if}
      </p>
    </div>

    {#if status?.configured && status.signedIn}
      <button
        type="button"
        class="btn btn-primary btn-sm"
        onclick={handleBackupNow}
        disabled={anyCloudActionBusy || loadingList}
      >
        <Icon name="cloud" size={14} />
        {backingUpNow ? "Mencadangkan…" : "Cadangkan Sekarang"}
      </button>
    {/if}
  </div>

  {#if statusError}
    <ErrorBanner message={statusError} onretry={refresh} />
  {:else if loadingStatus && !status}
    <div class="state-box" role="status">Memeriksa status Google Drive…</div>
  {:else if status && !status.configured}
    <div class="info-panel">
      <div class="info-panel-text">
        <div class="info-panel-title">Fitur belum aktif di versi ini</div>
        <p class="info-panel-desc">
          Cadangan Google Drive belum tersedia pada pemasangan aplikasi ini. Anda tetap dapat
          menyimpan dan memulihkan cadangan lokal di atas.
        </p>
      </div>
      <button type="button" class="btn btn-secondary" disabled>
        Masuk dengan Google
      </button>
    </div>
  {:else if status && !status.signedIn}
    <div class="signed-out-box">
      {#if signInWaiting}
        <div class="waiting-box" role="status">
          <div class="waiting-left">
            <span class="spinner" aria-hidden="true"></span>
            <div class="waiting-text">
              <div class="waiting-title">Menunggu persetujuan di browser…</div>
              <div class="waiting-desc">
                Pilih akun Google Anda dan izinkan akses di tab browser yang terbuka.
              </div>
            </div>
          </div>
          <button
            type="button"
            class="btn btn-secondary btn-sm"
            onclick={handleDismissSignInWait}
          >
            Batal
          </button>
        </div>
      {:else}
        <div class="signin-actions">
          <button
            type="button"
            class="btn btn-primary"
            onclick={handleSignIn}
            disabled={externalBusy}
          >
            <Icon name="cloud" size={16} />
            Masuk dengan Google
          </button>
        </div>
      {/if}

      {#if signInError}
        <ErrorBanner message={signInError} onretry={handleSignIn} />
      {/if}
    </div>
  {:else if status && status.signedIn}
    <!-- Account & auto-backup controls -->
    <div class="account-box">
      <div class="account-row">
        <div class="account-meta">
          <span class="account-label">Akun Google terhubung</span>
          <span class="account-email wrap-anywhere" title={status.email ?? undefined}>
            {status.email || "Akun Google"}
          </span>
        </div>
        <button
          type="button"
          class="btn btn-secondary btn-sm"
          onclick={handleSignOut}
          disabled={anyCloudActionBusy}
        >
          <Icon name="logout" size={14} />
          {signingOut ? "Keluar…" : "Keluar"}
        </button>
      </div>

      <div class="switch-row">
        <div class="switch-text">
          <span id="auto-cloud-label" class="switch-label">Cadangkan otomatis tiap hari</span>
          <span class="switch-desc">
            Unggah cadangan ke Drive secara berkala bila cadangan terakhir lebih dari 24 jam.
          </span>
        </div>
        <button
          type="button"
          role="switch"
          aria-checked={status.autoBackup}
          aria-labelledby="auto-cloud-label"
          class={["toggle-switch", status.autoBackup && "checked"]}
          onclick={handleToggleAutoBackup}
          disabled={anyCloudActionBusy}
        >
          <span class="toggle-thumb" aria-hidden="true"></span>
        </button>
      </div>

      <div class="last-cloud-meta tabular">
        {#if status.lastCloudBackupAt}
          <span>
            Cadangan terakhir:
            <strong>{formatRelativeTime(status.lastCloudBackupAt)}</strong>
            ({formatDateTime(status.lastCloudBackupAt)})
          </span>
        {:else}
          <span>Belum ada cadangan yang diunggah ke Google Drive.</span>
        {/if}
      </div>
    </div>

    {#if status.lastCloudError}
      <div class="soft-warning" role="status">
        <Icon name="alert" size={16} />
        <div class="soft-warning-content">
          <div class="soft-warning-title">Cadangan otomatis terakhir terkendala</div>
          <div class="soft-warning-msg wrap-anywhere">{status.lastCloudError}</div>
        </div>
      </div>
    {/if}

    <!-- Cloud backups list -->
    {#if listError}
      <ErrorBanner message={listError} onretry={loadCloudBackups} />
    {:else if loadingList}
      <div class="state-box" role="status">Memuat daftar cadangan di Google Drive…</div>
    {:else if cloudBackups.length === 0}
      <EmptyState
        title="Belum ada cadangan di Google Drive"
        description="Pilih 'Cadangkan Sekarang' untuk menyimpan salinan database toko pertama ke Google Drive Anda."
      >
        {#snippet action()}
          <button
            type="button"
            class="btn btn-primary btn-sm"
            onclick={handleBackupNow}
            disabled={anyCloudActionBusy}
          >
            <Icon name="cloud" size={14} />
            {backingUpNow ? "Mencadangkan…" : "Cadangkan Sekarang"}
          </button>
        {/snippet}
      </EmptyState>
    {:else}
      <div class="cloud-list-wrap" role="region" aria-label="Daftar cadangan Google Drive">
        <ul class="cloud-list">
          {#each cloudBackups as backup (backup.id)}
            <li class="cloud-item">
              <div class="cloud-item-info">
                <div class="mono cloud-item-name wrap-anywhere">
                  {backup.name}
                </div>
                <div class="cloud-item-meta tabular">
                  <span>{formatDateTime(backup.createdAt)}</span>
                  <span aria-hidden="true">•</span>
                  <span>{formatBytes(backup.sizeBytes)}</span>
                </div>
              </div>
              <div class="cloud-item-actions">
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  aria-label={`Pulihkan cadangan ${backup.name}`}
                  onclick={() => (restoreTarget = backup)}
                  disabled={anyCloudActionBusy}
                >
                  Pulihkan
                </button>
                <button
                  type="button"
                  class="btn btn-danger-outline btn-sm"
                  aria-label={`Hapus cadangan ${backup.name}`}
                  onclick={() => (deleteTarget = backup)}
                  disabled={anyCloudActionBusy}
                >
                  Hapus
                </button>
              </div>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {/if}
</section>

<ConfirmDialog
  open={restoreTarget !== null}
  title="Pulihkan Data dari Google Drive?"
  message={restoreTarget
    ? `Seluruh data saat ini akan diganti dengan cadangan "${restoreTarget.name}" (${formatDateTime(restoreTarget.createdAt)}). Cadangan pengaman lokal dari data saat ini akan dibuat otomatis sebelum data ditimpa.`
    : ""}
  confirmLabel="Pulihkan Data"
  danger={true}
  busy={restoring}
  onconfirm={handleConfirmRestore}
  oncancel={() => {
    if (!restoring) restoreTarget = null;
  }}
/>

<ConfirmDialog
  open={deleteTarget !== null}
  title="Hapus Cadangan di Google Drive?"
  message={deleteTarget
    ? `Cadangan "${deleteTarget.name}" (${formatDateTime(deleteTarget.createdAt)}) akan dihapus permanen dari Google Drive. Data lokal di komputer ini tidak berubah.`
    : ""}
  confirmLabel="Hapus Cadangan"
  danger={true}
  busy={deleting}
  onconfirm={handleConfirmDelete}
  oncancel={() => {
    if (!deleting) deleteTarget = null;
  }}
/>

<style>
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
    flex: 1 1 220px;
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

  .state-box {
    padding: var(--space-6);
    text-align: center;
    color: var(--text-muted);
    font-size: var(--text-sm);
  }

  .info-panel {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-4);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .info-panel-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .info-panel-title {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .info-panel-desc {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    line-height: 1.5;
  }

  .signed-out-box {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .signin-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }

  .waiting-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    border: 1px solid var(--accent-border);
  }

  .waiting-left {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    min-width: 0;
    flex: 1;
  }

  .waiting-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .waiting-title {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .waiting-desc {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    line-height: 1.45;
  }

  .spinner {
    width: 16px;
    height: 16px;
    margin-top: 2px;
    border-radius: 9999px;
    border: 2px solid var(--accent-border);
    border-top-color: var(--accent);
    flex-shrink: 0;
    animation: spin 700ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation: none;
      border-top-color: var(--accent);
      border-right-color: var(--accent);
    }
  }

  .account-box {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-radius: var(--radius-md);
    background: var(--bg-subtle);
    border: 1px solid var(--border);
  }

  .account-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
  }

  .account-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .account-label {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .account-email {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .switch-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--border);
  }

  .switch-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .switch-label {
    font-size: var(--text-sm);
    font-weight: 600;
    color: var(--text-primary);
  }

  .switch-desc {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    line-height: 1.4;
  }

  .toggle-switch {
    position: relative;
    width: 42px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--text-muted);
    border-radius: var(--radius-full);
    background: var(--text-muted);
    flex-shrink: 0;
    transition:
      background-color 150ms var(--ease-out),
      border-color 150ms var(--ease-out);
  }

  .toggle-switch::after {
    content: "";
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 44px;
    height: 44px;
  }

  :global(:root[data-theme="gelap"]) .toggle-switch:not(.checked),
  :global(:root[data-theme="malam"]) .toggle-switch:not(.checked) {
    background: var(--bg-app);
    border-color: var(--text-muted);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .toggle-switch:not(.checked) {
      background: var(--bg-app);
      border-color: var(--text-muted);
    }
  }

  .toggle-switch.checked {
    background: var(--accent-solid);
    border-color: var(--accent-solid);
  }

  .toggle-switch:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .toggle-thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 9999px;
    background: var(--switch-thumb);
    box-shadow: var(--shadow-sm);
  }

  @media (prefers-reduced-motion: no-preference) {
    .toggle-thumb {
      transition: transform 150ms var(--ease-out);
    }
  }

  .toggle-switch.checked .toggle-thumb {
    transform: translateX(18px);
  }

  .last-cloud-meta {
    font-size: var(--text-xs);
    color: var(--text-secondary);
    padding-top: var(--space-2);
    border-top: 1px solid var(--border);
  }

  .soft-warning {
    display: flex;
    align-items: flex-start;
    gap: var(--space-2);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: var(--text-xs);
    line-height: 1.45;
  }

  .soft-warning-content {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .soft-warning-title {
    font-weight: 700;
  }

  .soft-warning-msg {
    color: var(--text-primary);
  }

  .cloud-list-wrap {
    max-height: 440px;
    overflow-y: auto;
    overscroll-behavior: contain;
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
    scrollbar-width: thin;
    scrollbar-color: var(--border-strong) transparent;
  }

  .cloud-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .cloud-item {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .cloud-item:last-child {
    border-bottom: none;
  }

  .cloud-item-info {
    min-width: 0;
    flex: 1 1 200px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .cloud-item-name {
    font-size: var(--text-xs);
    font-weight: 600;
    color: var(--text-primary);
  }

  .cloud-item-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--text-secondary);
  }

  .cloud-item-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-shrink: 0;
  }

  @media (max-width: 520px) {
    .section-card {
      padding: var(--space-4);
    }

    .signin-actions :global(.btn),
    .info-panel :global(.btn) {
      width: 100%;
    }
  }
</style>
