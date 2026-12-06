<script lang="ts">
  import { onMount } from "svelte";
  import { afterNavigate, replaceState } from "$app/navigation";
  import { KasirController } from "./controller.svelte";
  import Etalase from "./variants/Etalase.svelte";
  import Perintah from "./variants/Perintah.svelte";
  import Loket from "./variants/Loket.svelte";

  const variants = [
    { name: "Etalase", component: Etalase },
    { name: "Perintah", component: Perintah },
    { name: "Loket", component: Loket },
  ] as const;

  function getInitialIndex(): number {
    if (typeof window === "undefined") return 0;
    const requested = Number.parseInt(
      new URLSearchParams(window.location.search).get("v") ?? "",
      10,
    );
    return requested >= 1 && requested <= variants.length ? requested - 1 : 0;
  }

  let current = $state(getInitialIndex());
  let ready = $state(false);
  let mountKey = $state(0);
  let ctl = $state(new KasirController());

  let itemEls = $state<(HTMLButtonElement | null)[]>([]);
  let highlightWidth = $state(0);
  let highlightLeft = $state(0);
  let routerReady = false;

  const ActiveVariant = $derived(variants[current].component);

  function moveHighlight() {
    const el = itemEls[current];
    if (!el) return;
    highlightWidth = el.offsetWidth;
    highlightLeft = el.offsetLeft;
  }

  function syncUrlParam(index: number) {
    if (!routerReady) return;
    const url = new URL(window.location.href);
    url.searchParams.set("v", String(index + 1));
    replaceState(url, {});
  }

  function setActive(index: number) {
    if (index < 0 || index >= variants.length) return;
    current = index;
    moveHighlight();
    syncUrlParam(index);
    mountKey += 1;
  }

  function replay() {
    const fresh = new KasirController();
    void fresh.load();
    ctl = fresh;
    mountKey += 1;
  }

  function handleKeydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    if (
      target &&
      (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) ||
        target.isContentEditable)
    ) {
      return;
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;

    const num = Number.parseInt(e.key, 10);
    if (num >= 1 && num <= variants.length) {
      setActive(num - 1);
    } else if (e.key === "ArrowRight") {
      setActive((current + 1) % variants.length);
    } else if (e.key === "ArrowLeft") {
      setActive((current - 1 + variants.length) % variants.length);
    } else if (e.key === "r" || e.key === "R") {
      replay();
    }
  }

  afterNavigate(() => {
    routerReady = true;
    const expected = String(current + 1);
    const param = new URLSearchParams(window.location.search).get("v");
    if (param !== expected) {
      syncUrlParam(current);
    }
  });

  onMount(() => {
    void ctl.load();
    moveHighlight();

    let raf2 = 0;
    const raf1 = requestAnimationFrame(() => {
      raf2 = requestAnimationFrame(() => {
        ready = true;
      });
    });

    return () => {
      cancelAnimationFrame(raf1);
      cancelAnimationFrame(raf2);
    };
  });
</script>

<svelte:window onresize={moveHighlight} onkeydown={handleKeydown} />

<div class="proto-stage">
  {#key mountKey}
    <ActiveVariant {ctl} />
  {/key}
</div>

<nav
  class="proto-picker"
  aria-label="Prototype variants"
  data-ready={ready ? "" : undefined}
>
  <span
    class="proto-picker-highlight"
    aria-hidden="true"
    style:width="{highlightWidth}px"
    style:transform="translateX({highlightLeft}px)"
  ></span>
  {#each variants as variant, i (variant.name)}
    <button
      bind:this={itemEls[i]}
      type="button"
      class="proto-picker-item"
      data-active={current === i ? "" : undefined}
      aria-current={current === i ? "true" : undefined}
      onclick={() => setActive(i)}
    >
      {variant.name}
    </button>
  {/each}
  <span class="proto-picker-divider" aria-hidden="true"></span>
  <button
    type="button"
    class="proto-picker-item proto-picker-replay"
    aria-label="Replay animation (R)"
    onclick={replay}
  >
    ↻
  </button>
</nav>

<style>
  .proto-stage {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 100%;
    padding-bottom: 72px;
  }

  .proto-picker {
    position: fixed;
    bottom: 24px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 2147483647;
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px;
    border-radius: 999px;
    background: rgba(10, 10, 10, 0.82);
    -webkit-backdrop-filter: blur(12px) saturate(1.4);
    backdrop-filter: blur(12px) saturate(1.4);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.08) inset,
      0 8px 24px rgba(0, 0, 0, 0.24),
      0 2px 6px rgba(0, 0, 0, 0.12);
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
    font-size: 13px;
    line-height: 1;
    -webkit-font-smoothing: antialiased;
    user-select: none;
    -webkit-user-select: none;
  }

  .proto-picker-highlight {
    position: absolute;
    top: 4px;
    left: 0;
    height: 28px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.12);
  }

  /* The slide is enabled only after first paint (data-ready), so load doesn't animate. */
  .proto-picker[data-ready] .proto-picker-highlight {
    transition:
      transform 250ms cubic-bezier(0.23, 1, 0.32, 1),
      width 250ms cubic-bezier(0.23, 1, 0.32, 1);
  }

  @media (prefers-reduced-motion: reduce) {
    .proto-picker[data-ready] .proto-picker-highlight {
      transition: none;
    }
  }

  .proto-picker-item {
    position: relative; /* sits above the highlight */
    display: flex;
    align-items: center;
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: rgba(255, 255, 255, 0.55);
    font: inherit;
    cursor: pointer;
    transition:
      color 150ms ease-out,
      transform 160ms cubic-bezier(0.23, 1, 0.32, 1);
  }

  @media (hover: hover) and (pointer: fine) {
    .proto-picker-item:hover {
      color: rgba(255, 255, 255, 0.85);
    }
  }

  .proto-picker-item:active {
    transform: scale(0.97);
  }

  .proto-picker-item:focus-visible {
    outline: 2px solid rgba(255, 255, 255, 0.4);
    outline-offset: 2px;
  }

  .proto-picker-item[data-active] {
    color: #fff;
  }

  .proto-picker-divider {
    width: 1px;
    height: 16px;
    margin: 0 4px;
    background: rgba(255, 255, 255, 0.12);
  }

  .proto-picker-replay {
    padding: 0 10px;
    font-size: 14px;
  }

  .proto-picker:global([data-position="top"]) {
    bottom: auto;
    top: 24px;
  }
</style>
