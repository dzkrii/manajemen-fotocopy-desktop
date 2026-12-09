/**
 * Menggeser "pil" penanda pilihan aktif di kontrol segmented.
 *
 * Dipasang pada `.segmented-track`. Penanda dibuat oleh action ini, lalu
 * diposisikan ke opsi aktif (`.segmented-option.active` atau `.pm-btn.active`)
 * lewat variabel CSS `--seg-x`, `--seg-y`, `--seg-w`, `--seg-h`. Yang dianimasikan hanya `transform` (lihat global.css), jadi
 * lebar opsi dibuat sama lewat CSS agar `--seg-w` tidak berubah antar pilihan.
 */
export function segmentedIndicator(track: HTMLElement) {
  const indicator = document.createElement("span");
  indicator.className = "segmented-indicator";
  indicator.setAttribute("aria-hidden", "true");
  track.prepend(indicator);

  let raf = 0;

  function measure() {
    const active = track.querySelector<HTMLElement>(".segmented-option.active, .pm-btn.active");
    if (!active || active.offsetWidth === 0) {
      indicator.dataset.empty = "true";
      return;
    }
    delete indicator.dataset.empty;
    indicator.style.setProperty("--seg-x", `${active.offsetLeft}px`);
    indicator.style.setProperty("--seg-y", `${active.offsetTop}px`);
    indicator.style.setProperty("--seg-w", `${active.offsetWidth}px`);
    indicator.style.setProperty("--seg-h", `${active.offsetHeight}px`);
  }

  function schedule() {
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(measure);
  }

  // Posisi awal tanpa animasi; transisi baru dinyalakan setelah frame pertama.
  measure();
  const enable = requestAnimationFrame(() => {
    requestAnimationFrame(() => indicator.classList.add("ready"));
  });

  const mutations = new MutationObserver(schedule);
  mutations.observe(track, {
    subtree: true,
    attributes: true,
    attributeFilter: ["class", "aria-checked", "aria-selected"],
    childList: true,
  });

  const resize = new ResizeObserver(schedule);
  resize.observe(track);

  return {
    destroy() {
      cancelAnimationFrame(raf);
      cancelAnimationFrame(enable);
      mutations.disconnect();
      resize.disconnect();
      indicator.remove();
    },
  };
}
