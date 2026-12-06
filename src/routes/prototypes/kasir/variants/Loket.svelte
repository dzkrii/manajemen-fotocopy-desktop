<script lang="ts">
  import type { KasirController } from "../controller.svelte";
  import CartDrawer from "./loket/CartDrawer.svelte";
  import StepBayar from "./loket/StepBayar.svelte";
  import StepPilih from "./loket/StepPilih.svelte";
  import SuccessScreen from "./loket/SuccessScreen.svelte";

  let { ctl }: { ctl: KasirController } = $props();

  type Step = "pilih" | "bayar";

  let step = $state<Step>("pilih");
  let drawerOpen = $state(false);
  let transitionDir = $state<"forward" | "back">("forward");
  let animateStep = $state(false);

  function goToBayar(viaKeyboard = false) {
    if (ctl.cart.length === 0) return;
    drawerOpen = false;
    transitionDir = "forward";
    animateStep = !viaKeyboard;
    step = "bayar";
  }

  function goToPilih(viaKeyboard = false) {
    ctl.submitError = null;
    transitionDir = "back";
    animateStep = !viaKeyboard;
    step = "pilih";
  }

  function startNewTransaction(viaKeyboard = false) {
    ctl.dismissSuccess();
    drawerOpen = false;
    transitionDir = "back";
    animateStep = !viaKeyboard;
    step = "pilih";
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    const isTextField =
      target !== null &&
      (/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName) ||
        target.isContentEditable);
    const isInteractiveButton =
      target !== null && /^(BUTTON|A)$/.test(target.tagName);

    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      e.preventDefault();
      if (ctl.lastSuccess) {
        startNewTransaction(true);
      } else if (step === "pilih" && ctl.cart.length > 0) {
        goToBayar(true);
      } else if (step === "bayar") {
        void ctl.checkout();
      }
      return;
    }

    if (e.metaKey || e.ctrlKey || e.altKey) return;

    if (e.key === "Escape") {
      if (ctl.lastSuccess) {
        e.preventDefault();
        startNewTransaction(true);
        return;
      }
      if (step === "pilih") {
        if (drawerOpen) {
          e.preventDefault();
          drawerOpen = false;
        } else if (ctl.searchQuery.trim().length > 0) {
          e.preventDefault();
          ctl.searchQuery = "";
        }
      } else if (step === "bayar") {
        e.preventDefault();
        goToPilih(true);
      }
      return;
    }

    if (
      (e.key === "/" || e.key === "F2") &&
      !isTextField &&
      step === "pilih" &&
      !ctl.lastSuccess
    ) {
      e.preventDefault();
      drawerOpen = false;
      const searchEl = document.querySelector<HTMLInputElement>(
        ".loket-root .search-input",
      );
      searchEl?.focus();
      return;
    }

    if (e.key === "Enter" && !isTextField && !isInteractiveButton) {
      if (ctl.lastSuccess) {
        e.preventDefault();
        startNewTransaction(true);
      } else if (step === "pilih" && ctl.cart.length > 0) {
        e.preventDefault();
        goToBayar(true);
      } else if (step === "bayar") {
        e.preventDefault();
        void ctl.checkout();
      }
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="loket-root">
  {#if ctl.lastSuccess}
    <SuccessScreen
      transaction={ctl.lastSuccess}
      animateEntrance={true}
      onNewTransaction={() => startNewTransaction(false)}
    />
  {:else if step === "pilih"}
    <div
      class={[
        "step-pane",
        animateStep && (transitionDir === "back" ? "enter-back" : "enter-forward"),
      ]}
    >
      <StepPilih
        {ctl}
        onOpenDrawer={() => (drawerOpen = true)}
        onProceed={() => goToBayar(false)}
      />
    </div>

    <CartDrawer
      {ctl}
      open={drawerOpen}
      onClose={() => (drawerOpen = false)}
      onProceed={() => goToBayar(false)}
    />
  {:else}
    <div
      class={[
        "step-pane",
        animateStep && (transitionDir === "forward" ? "enter-forward" : "enter-back"),
      ]}
    >
      <StepBayar {ctl} onBack={() => goToPilih(false)} />
    </div>
  {/if}
</div>

<style>
  .loket-root {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 100%;
    width: 100%;
  }

  .step-pane {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 100%;
  }

  .step-pane.enter-forward {
    animation: loketStepForward 160ms var(--ease-out);
  }

  .step-pane.enter-back {
    animation: loketStepBack 160ms var(--ease-out);
  }

  @keyframes loketStepForward {
    from {
      opacity: 0;
      transform: translateX(12px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  @keyframes loketStepBack {
    from {
      opacity: 0;
      transform: translateX(-12px);
    }
    to {
      opacity: 1;
      transform: translateX(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .step-pane.enter-forward,
    .step-pane.enter-back {
      animation: none;
    }
  }
</style>
