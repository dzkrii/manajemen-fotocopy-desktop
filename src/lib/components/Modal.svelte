<script module lang="ts">
  let nextModalId = 1;
  const modalStack: HTMLElement[] = [];
  let savedBodyOverflow: string | null = null;
  let inertedTargets: { el: HTMLElement; prevInert: boolean }[] = [];

  function lockBackground() {
    if (typeof document === "undefined") return;
    if (savedBodyOverflow === null) {
      savedBodyOverflow = document.body.style.overflow;
      document.body.style.overflow = "hidden";
    }
    if (inertedTargets.length === 0) {
      const appShell = document.querySelector<HTMLElement>(".app-shell");
      if (appShell) {
        inertedTargets.push({ el: appShell, prevInert: appShell.inert });
        appShell.inert = true;
      }
    }
  }

  function unlockBackgroundIfEmpty() {
    if (typeof document === "undefined" || modalStack.length > 0) return;
    for (const entry of inertedTargets) {
      entry.el.inert = entry.prevInert;
    }
    inertedTargets = [];
    if (savedBodyOverflow !== null) {
      document.body.style.overflow = savedBodyOverflow;
      savedBodyOverflow = null;
    }
  }
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "$lib/components/Icon.svelte";

  interface Props {
    open: boolean;
    title: string;
    onclose: () => void;
    width?: string;
    description?: string;
    variant?: "default" | "confirm";
    danger?: boolean;
    showCloseButton?: boolean;
    closeOnBackdrop?: boolean;
    initialFocus?: "auto" | "dialog";
    children?: Snippet;
    footer?: Snippet;
  }

  let {
    open,
    title,
    onclose,
    width = "620px",
    description,
    variant = "default",
    danger = false,
    showCloseButton,
    closeOnBackdrop = true,
    initialFocus = "auto",
    children,
    footer,
  }: Props = $props();

  const titleId = `modal-title-${nextModalId++}`;
  const descId = `modal-desc-${nextModalId}`;
  const hasCloseButton = $derived(showCloseButton ?? !footer);
  const showBody = $derived(Boolean(children) && variant !== "confirm");

  let backdropEl = $state<HTMLDivElement | null>(null);
  let dialogEl = $state<HTMLDivElement | null>(null);
  let bodyEl = $state<HTMLDivElement | null>(null);
  let footerEl = $state<HTMLDivElement | null>(null);

  const FOCUSABLE_SELECTOR =
    'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

  function getFocusable(container: HTMLElement | null): HTMLElement[] {
    if (!container) return [];
    return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
      (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== "hidden",
    );
  }

  $effect(() => {
    if (!open || !backdropEl || !dialogEl) return;

    const currentBackdrop = backdropEl;
    const currentDialog = dialogEl;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;

    if (currentBackdrop.parentElement !== document.body) {
      document.body.appendChild(currentBackdrop);
    }

    modalStack.push(currentDialog);
    lockBackground();

    const handleKeydown = (e: KeyboardEvent) => {
      if (modalStack[modalStack.length - 1] !== currentDialog) return;

      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onclose();
        return;
      }

      if (e.key === "Tab") {
        const focusables = getFocusable(currentDialog);
        if (focusables.length === 0) {
          e.preventDefault();
          currentDialog.focus();
          return;
        }
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        const active = document.activeElement as HTMLElement | null;

        if (e.shiftKey) {
          if (!active || active === first || active === currentDialog || !currentDialog.contains(active)) {
            e.preventDefault();
            last.focus();
          }
        } else if (!active || active === last || !currentDialog.contains(active)) {
          e.preventDefault();
          first.focus();
        }
      }
    };

    window.addEventListener("keydown", handleKeydown, true);

    queueMicrotask(() => {
      if (!currentDialog.isConnected) return;
      if (initialFocus === "dialog") {
        currentDialog.focus();
        return;
      }
      const explicit = currentDialog.querySelector<HTMLElement>("[data-modal-initial-focus]");
      const target =
        (explicit && !explicit.hasAttribute("disabled") ? explicit : null) ??
        getFocusable(bodyEl)[0] ??
        getFocusable(footerEl)[0] ??
        getFocusable(currentDialog)[0] ??
        currentDialog;
      target.focus();
    });

    return () => {
      window.removeEventListener("keydown", handleKeydown, true);
      const idx = modalStack.lastIndexOf(currentDialog);
      if (idx !== -1) modalStack.splice(idx, 1);
      unlockBackgroundIfEmpty();
      queueMicrotask(() => {
        if (opener && opener.isConnected && opener.closest("[inert]") === null) {
          opener.focus();
        } else {
          const fallback = document.querySelector<HTMLElement>(
            "main h1[tabindex], main button:not([disabled]), main input:not([disabled])",
          );
          fallback?.focus();
        }
      });
    };
  });
</script>

{#if open}
  <div
    bind:this={backdropEl}
    class="modal-backdrop"
    data-modal-backdrop
    role="presentation"
    onclick={(e) => {
      if (closeOnBackdrop && e.target === e.currentTarget) onclose();
    }}
  >
    <div class="modal-frame" style:max-width={width}>
      <button
        type="button"
        class="sheet-grab-btn"
        aria-label="Tutup"
        onclick={onclose}
      >
        <span class="sheet-grab-pill" aria-hidden="true"></span>
      </button>

      <div
        bind:this={dialogEl}
        class={["modal-panel", variant === "confirm" && "modal-confirm"]}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={description ? descId : undefined}
        tabindex="-1"
      >
        <div class={["modal-header", !showBody && "modal-header-only"]}>
          <div class="modal-header-text">
            <h2 id={titleId} class={["modal-title wrap-anywhere", danger && "modal-title-danger"]}>
              {title}
            </h2>
            {#if description}
              <p id={descId} class="modal-description wrap-anywhere">{description}</p>
            {/if}
          </div>
          {#if hasCloseButton}
            <button
              type="button"
              class="icon-close"
              aria-label="Tutup dialog"
              onclick={onclose}
            >
              <Icon name="close" size={14} />
            </button>
          {/if}
        </div>
        {#if showBody && children}
          <div bind:this={bodyEl} class="modal-body">
            {@render children()}
          </div>
        {/if}
        {#if footer}
          <div bind:this={footerEl} class="modal-footer">
            {@render footer()}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    --modal-backdrop: color-mix(in srgb, var(--text-primary) 30%, transparent);
    --modal-shadow:
      0 0 0 1px color-mix(in srgb, var(--text-primary) 7%, transparent),
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 14%, transparent),
      0 6px 8px -4px color-mix(in srgb, var(--text-primary) 14%, transparent);
    --modal-header-bg: var(--bg-surface);
    --modal-line: var(--border);
    --modal-focus-ring: var(--text-muted);
    --modal-well-bg: var(--bg-hover);
    --modal-well-focus: var(--bg-active);
    --modal-btn-bg: var(--bg-surface);
    --modal-btn-hover: var(--bg-hover);
    --modal-btn-shadow:
      0 1px 2px 0 color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 0 0 1px color-mix(in srgb, var(--text-primary) 8%, transparent);
    --modal-primary-shadow: 0 0 0 1px var(--bg-surface);
    --modal-danger-shadow: none;
    --modal-grab-pill-bg: var(--switch-thumb);
    --modal-grab-shadow:
      inset 0 -0.5px 0 color-mix(in srgb, var(--text-primary) 8%, transparent),
      0 0 0 0.5px color-mix(in srgb, var(--text-primary) 12%, transparent),
      0 1px 2px color-mix(in srgb, var(--text-primary) 28%, transparent);

    position: fixed;
    inset: 0;
    z-index: 100;
    background: var(--modal-backdrop);
    backdrop-filter: blur(2px);
    -webkit-backdrop-filter: blur(2px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
    overscroll-behavior: none;
    animation: modal-backdrop-in 200ms var(--ease-out);
  }

  :global(:root[data-theme="gelap"]) .modal-backdrop,
  :global(:root[data-theme="malam"]) .modal-backdrop {
    --modal-backdrop: color-mix(in srgb, var(--bg-app) 88%, transparent);
    --modal-shadow:
      0 0 0 0.5px var(--border-strong),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent),
      0 6px 8px -4px color-mix(in srgb, var(--backdrop) 85%, transparent);
    --modal-header-bg: var(--bg-subtle);
    --modal-well-bg: var(--bg-subtle);
    --modal-well-focus: var(--bg-hover);
    --modal-btn-bg: var(--bg-hover);
    --modal-btn-hover: var(--bg-active);
    --modal-btn-shadow:
      0 0 0 0.5px var(--border-strong),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --modal-primary-shadow:
      0 0 0 0.5px var(--accent-solid),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --modal-danger-shadow:
      0 0 0 0.5px var(--danger-solid),
      0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
    --modal-grab-pill-bg: var(--accent-contrast);
    --modal-grab-shadow:
      inset 0 -0.5px 0 color-mix(in srgb, var(--bg-app) 8%, transparent),
      0 0 0 0.5px color-mix(in srgb, var(--bg-app) 24%, transparent),
      0 1px 2px color-mix(in srgb, var(--backdrop) 80%, transparent);
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .modal-backdrop {
      --modal-backdrop: color-mix(in srgb, var(--bg-app) 88%, transparent);
      --modal-shadow:
        0 0 0 0.5px var(--border-strong),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent),
        0 6px 8px -4px color-mix(in srgb, var(--backdrop) 85%, transparent);
      --modal-header-bg: var(--bg-subtle);
      --modal-well-bg: var(--bg-subtle);
      --modal-well-focus: var(--bg-hover);
      --modal-btn-bg: var(--bg-hover);
      --modal-btn-hover: var(--bg-active);
      --modal-btn-shadow:
        0 0 0 0.5px var(--border-strong),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --modal-primary-shadow:
        0 0 0 0.5px var(--accent-solid),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --modal-danger-shadow:
        0 0 0 0.5px var(--danger-solid),
        0 1px 2px 0 color-mix(in srgb, var(--backdrop) 85%, transparent);
      --modal-grab-pill-bg: var(--accent-contrast);
      --modal-grab-shadow:
        inset 0 -0.5px 0 color-mix(in srgb, var(--bg-app) 8%, transparent),
        0 0 0 0.5px color-mix(in srgb, var(--bg-app) 24%, transparent),
        0 1px 2px color-mix(in srgb, var(--backdrop) 80%, transparent);
    }
  }

  .modal-frame {
    width: 100%;
    max-height: calc(100dvh - 32px);
    display: flex;
    flex-direction: column;
    position: relative;
  }

  .sheet-grab-btn {
    display: none;
  }

  .modal-panel {
    width: 100%;
    min-height: 0;
    flex: 1 1 auto;
    background: var(--bg-surface);
    border: none;
    border-radius: var(--radius-md);
    box-shadow: var(--modal-shadow);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transform-origin: center;
    animation: modal-fade 200ms var(--ease-out);
  }

  .modal-panel:focus {
    outline: none;
  }

  @keyframes modal-backdrop-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes modal-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes modal-enter {
    from {
      opacity: 0;
      transform: translateY(16px);
      filter: blur(4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
      filter: blur(0);
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .modal-panel {
      animation: modal-enter 240ms var(--ease-out);
    }
  }

  .modal-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-5) var(--space-5) var(--space-4);
    background: var(--modal-header-bg);
    border-bottom: 0.5px solid var(--modal-line);
    border-radius: var(--radius-md) var(--radius-md) 0 0;
  }

  .modal-header-only {
    border-bottom: none;
  }

  .modal-header-text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    flex: 1;
  }

  .modal-title {
    font-size: 16px;
    font-weight: 500;
    line-height: 24px;
    color: var(--text-primary);
    text-wrap: balance;
    min-width: 0;
  }

  .modal-title-danger {
    color: var(--danger);
  }

  .modal-description {
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    color: var(--text-secondary);
    text-wrap: pretty;
  }

  .icon-close {
    position: relative;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    padding: 0;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    transition:
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out),
      transform 150ms var(--ease-out);
  }

  .icon-close:active {
    transform: scale(0.92);
  }

  .icon-close:focus-visible {
    outline: 2px solid var(--modal-focus-ring);
    outline-offset: 2px;
  }

  @media (hover: hover) and (pointer: fine) {
    .icon-close:hover {
      background: var(--bg-hover);
      color: var(--text-primary);
    }
  }

  @media (pointer: coarse) {
    .icon-close::after {
      content: "";
      position: absolute;
      left: 50%;
      top: 50%;
      width: max(100%, 44px);
      height: max(100%, 44px);
      transform: translate(-50%, -50%);
    }
  }

  .modal-body {
    padding: var(--space-4) var(--space-5);
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border-top: 0.5px solid var(--modal-line);
    background: var(--bg-surface);
  }

  .modal-footer :global(> :only-child) {
    margin-left: auto;
  }

  .modal-footer :global(.btn) {
    min-height: 36px;
    padding: 8px 14px;
    border: none;
    border-radius: var(--radius-sm);
    font-size: 13px;
    font-weight: 500;
    line-height: 20px;
    letter-spacing: -0.01em;
    transition:
      transform 150ms var(--ease-out),
      background-color 150ms var(--ease-out),
      color 150ms var(--ease-out),
      filter 150ms var(--ease-out);
  }

  .modal-footer :global(.btn:active:not(:disabled):not([aria-disabled="true"])) {
    transform: scale(0.97);
  }

  .modal-footer :global(.btn:focus-visible) {
    outline: 2px solid var(--modal-focus-ring);
    outline-offset: 2px;
  }

  .modal-footer :global(.btn-secondary) {
    background: var(--modal-btn-bg);
    color: var(--text-primary);
    box-shadow: var(--modal-btn-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .modal-footer :global(.btn-secondary:hover:not(:disabled):not([aria-disabled="true"])) {
      background: var(--modal-btn-hover);
    }
  }

  .modal-footer :global(.btn-primary) {
    background: var(--accent-solid);
    color: var(--accent-contrast);
    box-shadow: var(--modal-primary-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .modal-footer :global(.btn-primary:hover:not(:disabled):not([aria-disabled="true"])) {
      background: var(--accent-solid-hover);
    }
  }

  .modal-footer :global(.btn-danger) {
    background: var(--danger-solid);
    color: var(--danger-contrast);
    box-shadow: var(--modal-danger-shadow);
  }

  @media (hover: hover) and (pointer: fine) {
    .modal-footer :global(.btn-danger:hover:not(:disabled):not([aria-disabled="true"])) {
      background: var(--danger-solid-hover);
    }
  }

  .modal-footer :global(.btn:disabled),
  .modal-footer :global(.btn[aria-disabled="true"]) {
    opacity: 0.6;
    cursor: not-allowed;
  }

  :global(:root[data-theme="gelap"]) .modal-footer :global(.btn-primary:disabled),
  :global(:root[data-theme="gelap"]) .modal-footer :global(.btn-primary[aria-disabled="true"]),
  :global(:root[data-theme="malam"]) .modal-footer :global(.btn-primary:disabled),
  :global(:root[data-theme="malam"]) .modal-footer :global(.btn-primary[aria-disabled="true"]) {
    opacity: 1;
    background: var(--bg-hover);
    color: var(--text-muted);
    box-shadow: none;
  }

  @media (prefers-color-scheme: dark) {
    :global(:root:not([data-theme])) .modal-footer :global(.btn-primary:disabled),
    :global(:root:not([data-theme])) .modal-footer :global(.btn-primary[aria-disabled="true"]) {
      opacity: 1;
      background: var(--bg-hover);
      color: var(--text-muted);
      box-shadow: none;
    }
  }

  @keyframes sheet-enter {
    from {
      transform: translateY(calc(100% + 48px));
    }
    to {
      transform: translateY(0);
    }
  }

  @media screen and (max-width: 47.99rem) {
    .modal-backdrop {
      align-items: flex-end;
      padding: 0;
    }

    .modal-frame {
      max-width: 100% !important;
      max-height: calc(100dvh - env(safe-area-inset-top) - 24px);
    }

    @media (prefers-reduced-motion: no-preference) {
      .modal-frame {
        animation: sheet-enter 320ms var(--ease-out);
      }

      .modal-panel {
        animation: none;
      }
    }

    .sheet-grab-btn {
      position: absolute;
      left: 50%;
      bottom: 100%;
      transform: translateX(-50%);
      width: 88px;
      height: 44px;
      display: flex;
      align-items: flex-end;
      justify-content: center;
      padding-bottom: 12px;
      background: transparent;
      border: none;
      cursor: pointer;
      -webkit-tap-highlight-color: transparent;
    }

    .sheet-grab-pill {
      display: block;
      width: 36px;
      height: 5px;
      border-radius: var(--radius-full);
      background: var(--modal-grab-pill-bg);
      box-shadow: var(--modal-grab-shadow);
      transition: transform 150ms var(--ease-out);
    }

    .sheet-grab-btn:active .sheet-grab-pill {
      transform: scale(0.94);
    }

    .sheet-grab-btn:focus-visible {
      outline: none;
    }

    .sheet-grab-btn:focus-visible .sheet-grab-pill {
      outline: 2px solid var(--modal-grab-pill-bg);
      outline-offset: 2px;
    }

    .modal-panel {
      border-radius: 14px 14px 0 0;
      box-shadow: 0 -0.5px 0 0 var(--modal-line), var(--modal-shadow);
    }

    .modal-header {
      padding: var(--space-5) var(--space-5) var(--space-2);
      background: var(--bg-surface);
      border-bottom: none;
      border-radius: 14px 14px 0 0;
    }

    .modal-title {
      font-size: 20px;
      line-height: 28px;
    }

    .modal-description {
      font-size: 14px;
      line-height: 20px;
    }

    .icon-close {
      display: none;
    }

    .modal-body {
      padding: var(--space-3) var(--space-5) var(--space-4);
    }

    .modal-footer {
      flex-direction: column-reverse;
      align-items: stretch;
      gap: var(--space-2);
      padding: var(--space-3) var(--space-5) max(24px, calc(12px + env(safe-area-inset-bottom)));
      border-top: 0.5px solid var(--modal-line);
    }

    .modal-footer :global(> :only-child) {
      margin-left: 0;
    }

    .modal-footer :global(.btn) {
      width: 100%;
      min-height: 44px;
      justify-content: center;
      font-size: 15px;
      line-height: 24px;
    }
  }
</style>
