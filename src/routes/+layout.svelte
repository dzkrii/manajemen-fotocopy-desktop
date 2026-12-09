<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { afterNavigate } from "$app/navigation";
  import "$lib/styles/tokens.css";
  import "$lib/styles/global.css";
  import Icon from "$lib/components/Icon.svelte";
  import ToastHost from "$lib/components/ToastHost.svelte";
  import { settingsStore } from "$lib/stores/settings.svelte";
  import { themeStore } from "$lib/stores/theme.svelte";

  let { children } = $props();

  const isTauri =
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);

  const navItems = [
    { href: "/", label: "Kasir", icon: "cashier" as const },
    { href: "/riwayat", label: "Riwayat transaksi", icon: "history" as const },
    { href: "/layanan", label: "Layanan & harga", icon: "services" as const },
    { href: "/stok", label: "Stok", icon: "stock" as const },
    { href: "/laporan", label: "Laporan", icon: "report" as const },
    { href: "/pengaturan", label: "Pengaturan", icon: "settings" as const },
  ];

  const storeDisplayName = $derived(
    settingsStore.settings.storeName.trim() || "Toko Fotocopy",
  );

  let keyboardNavigation = false;
  afterNavigate(({ from, to }) => {
    if (from?.url && to?.url && from.url.pathname !== to.url.pathname && keyboardNavigation) {
      document.getElementById("main-content")?.focus();
    }
    keyboardNavigation = false;
  });

  onMount(() => {
    const onKeydown = (event: KeyboardEvent) => { if (event.key === "Tab" || event.key === "Enter") keyboardNavigation = true; };
    const onPointer = () => { keyboardNavigation = false; };
    window.addEventListener("keydown", onKeydown);
    window.addEventListener("pointerdown", onPointer);
    themeStore.load();
    const stopThemeListener = themeStore.startListening();
    settingsStore.load();
    return () => {
      stopThemeListener();
      window.removeEventListener("keydown", onKeydown);
      window.removeEventListener("pointerdown", onPointer);
    };
  });

  function isActive(href: string): boolean {
    const pathname = page.url.pathname;
    if (href === "/") return pathname === "/";
    return pathname === href || pathname.startsWith(`${href}/`);
  }
</script>

<svelte:head>
  <title>{storeDisplayName}</title>
</svelte:head>

<a class="skip-link" href="#main-content">Lewati ke konten</a>
<div class="app-shell">
  <aside class="sidebar" aria-label="Navigasi utama">
    <div class="brand">
      <div class="brand-mark" aria-hidden="true">FC</div>
      <div class="brand-text">
        <div class="brand-name" title={storeDisplayName}>{storeDisplayName}</div>
        <div class="brand-mode">
          {isTauri ? "Lokal SQLite" : "Mode Simulasi (Mock)"}
        </div>
      </div>
    </div>

    <nav class="nav-list">
      {#each navItems as item (item.href)}
        {@const active = isActive(item.href)}
        <a
          href={item.href}
          class={["nav-link", active && "active"]}
          aria-current={active ? "page" : undefined}
        >
          <Icon name={item.icon} size={18} />
          <span class="nav-label">{item.label}</span>
        </a>
      {/each}
    </nav>

    <div class="sidebar-footer">
      <div class="shortcut-hint">
        <span class="kbd">/</span> atau <span class="kbd">F2</span> cari layanan
      </div>
      <div class="shortcut-hint">
        <span class="kbd">Ctrl+Enter</span> bayar cepat
      </div>
    </div>
  </aside>

  <main id="main-content" class="main-content" tabindex="-1">
    {@render children()}
  </main>
</div>

<ToastHost />

<style>
  .skip-link {
    position: fixed;
    top: 0;
    left: 0;
    z-index: 100;
    padding: var(--space-3);
    background: var(--bg-surface);
    color: var(--text-primary);
    transform: translateY(-150%);
  }

  .skip-link:focus { transform: translateY(0); }

  .app-shell {
    display: flex;
    min-height: 100vh;
    width: 100%;
    background: var(--bg-app);
  }

  .sidebar {
    width: 232px;
    flex-shrink: 0;
    background: var(--bg-surface);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    position: sticky;
    top: 0;
    height: 100vh;
  }

  .brand {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
    padding: var(--space-4);
    border-bottom: 1px solid var(--border);
  }

  .brand-mark {
    width: 34px;
    height: 34px;
    border-radius: var(--radius-md);
    background: var(--accent-solid);
    color: var(--accent-contrast);
    font-weight: 800;
    font-size: var(--text-sm);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    letter-spacing: 0.02em;
  }

  .brand-text {
    flex: 1;
    min-width: 0;
  }

  .brand-name {
    font-size: var(--text-sm);
    font-weight: 700;
    color: var(--text-primary);
    line-height: 1.3;
    overflow-wrap: break-word;
  }

  .brand-mode {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .nav-list {
    padding: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
  }

  .nav-link {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    border-radius: var(--radius-md);
    font-size: var(--text-sm);
    font-weight: 500;
    color: var(--text-secondary);
    border: 1px solid transparent;
  }

  @media (hover: hover) and (pointer: fine) {
    .nav-link:hover:not(.active) {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  .nav-link.active {
    background: var(--bg-active);
    color: var(--text-primary);
    font-weight: 600;
  }

  .nav-label {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sidebar-footer {
    padding: var(--space-3) var(--space-4);
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: var(--text-xs);
    color: var(--text-muted);
  }

  .shortcut-hint {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-wrap: wrap;
  }

  .main-content {
    flex: 1;
    min-width: 0;
    min-height: 100vh;
    display: flex;
    flex-direction: column;
  }

  @media (max-width: 860px) {
    .skip-link {
    position: fixed;
    top: 0;
    left: 0;
    z-index: 100;
    padding: var(--space-3);
    background: var(--bg-surface);
    color: var(--text-primary);
    transform: translateY(-150%);
  }

  .skip-link:focus { transform: translateY(0); }

  .app-shell {
      flex-direction: column;
    }

    .sidebar {
      width: 100%;
      height: auto;
      position: static;
      border-right: none;
      border-bottom: 1px solid var(--border);
    }

    .nav-list {
      mask-image: linear-gradient(to right, transparent, black 12px, black calc(100% - 24px), transparent);
      flex-direction: row;
      overflow-x: auto;
      padding: var(--space-2) var(--space-3);
    }

    .nav-link {
      flex-shrink: 0;
    }

    .sidebar-footer {
      display: none;
    }
  }
</style>
