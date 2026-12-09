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
    children: Snippet;
    footer?: Snippet;
  }

  let { open, title, onclose, width = "560px", children, footer }: Props = $props();
  const titleId = `modal-title-${nextModalId++}`;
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
      if (e.target === e.currentTarget) onclose();
    }}
  >
    <div
      bind:this={dialogEl}
      class="modal-panel"
      role="dialog"
      aria-modal="true"
      aria-labelledby={titleId}
      tabindex="-1"
      style:max-width={width}
    >
      <div class="modal-header">
        <h2 id={titleId} class="modal-title wrap-anywhere">{title}</h2>
        <button
          type="button"
          class="btn btn-ghost btn-sm icon-close"
          aria-label="Tutup dialog"
          onclick={onclose}
        >
          <Icon name="close" size={16} />
        </button>
      </div>
      <div bind:this={bodyEl} class="modal-body">
        {@render children()}
      </div>
      {#if footer}
        <div bind:this={footerEl} class="modal-footer">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: var(--backdrop);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
    overscroll-behavior: contain;
  }

  .modal-panel {
    width: 100%;
    max-height: calc(100dvh - 32px);
    background: var(--bg-surface);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-md);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transform-origin: center;
    animation: modal-fade 150ms var(--ease-out);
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
      transform: scale(0.98);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .modal-panel {
      animation: modal-enter 180ms var(--ease-out);
    }
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-4) var(--space-5);
    border-bottom: 1px solid var(--border);
  }

  .modal-title {
    font-size: var(--text-lg);
    font-weight: 700;
    line-height: 1.25;
    text-wrap: balance;
    min-width: 0;
  }

  .icon-close {
    flex-shrink: 0;
    min-width: 36px;
    min-height: 36px;
    padding: 0;
  }

  .modal-body {
    padding: var(--space-5);
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .modal-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-5);
    border-top: 1px solid var(--border);
    background: var(--bg-subtle);
  }
</style>
