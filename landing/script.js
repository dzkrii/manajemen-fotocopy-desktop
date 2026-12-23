const kurangiGerak = matchMedia('(prefers-reduced-motion: reduce)');

// Tombol unduh menyesuaikan sistem operasi pengunjung. Tanpa JS, bawaannya Windows.
const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);
const windows = /Windows/.test(navigator.userAgent);
if (linux) {
  document.querySelectorAll('[data-os-nama]').forEach((e) => (e.textContent = 'Linux'));
  document.querySelectorAll('.os-ikon use').forEach((e) => e.setAttribute('href', '#i-linux'));
  const lain = document.querySelector('[data-os-lain]');
  lain.textContent = 'Windows';
  lain.href = document.querySelector('[data-os=windows]').href;
}
if (linux || windows) {
  document.querySelectorAll(`[data-os=${linux ? 'linux' : 'windows'}]`).forEach((e) => e.classList.add('ini'));
}

// Menu tertutup saat klik di luar, memilih isinya, atau menekan Escape.
const menu = [...document.querySelectorAll('.unduh, .menu-hp')];
addEventListener('click', (e) => {
  menu.forEach((m) => {
    if (!m.contains(e.target) || e.target.closest('.menu a')) m.open = false;
  });
});
addEventListener('keydown', (e) => {
  if (e.key !== 'Escape') return;
  menu.filter((m) => m.open).forEach((m) => {
    m.open = false;
    m.querySelector('summary').focus();
  });
});

// Elemen yang muncul saat pertama terlihat.
const pengamat = new IntersectionObserver((daftar) => {
  daftar.filter((d) => d.isIntersecting).forEach((d) => {
    d.target.classList.add('terlihat');
    pengamat.unobserve(d.target);
  });
}, { threshold: 0.4 });
document.documentElement.classList.add('js');
document.querySelectorAll('[data-muncul], .kecil').forEach((e) => pengamat.observe(e));

// Tur: 4 langkah per tab, 2,2 detik per langkah.
const tur = document.querySelector('[data-tur]');
const LANGKAH = 2200;
const tab = [...tur.querySelectorAll('[role=tab]')];
const panel = tab.map((t) => document.getElementById(t.getAttribute('aria-controls')));
const daftarTab = tur.querySelector('.tabs');
const penanda = tur.querySelector('.penanda');
const kemajuan = tur.querySelector('.kemajuan');
const tombolJeda = tur.querySelector('[data-jeda]');
let aktif = 0;
let langkah = 0;
let lewat = 0; // milidetik berjalan di langkah ini
let jeda = kurangiGerak.matches;
let tampak = false;
let terakhir = 0;

function muatGambar(p) {
  p.querySelectorAll('[data-srcset]').forEach((s) => { s.srcset = s.dataset.srcset; delete s.dataset.srcset; });
  p.querySelectorAll('[data-src]').forEach((i) => { i.src = i.dataset.src; delete i.dataset.src; });
}
function letakPenanda() {
  const t = tab[aktif];
  penanda.style.width = `${t.offsetWidth}px`;
  penanda.style.height = `${t.offsetHeight}px`;
  penanda.style.translate = `${t.offsetLeft}px ${t.offsetTop}px`;
}
function gambarKemajuan() {
  kemajuan.style.scale = `${Math.min(1, (langkah * LANGKAH + lewat) / (4 * LANGKAH))} 1`;
}
function keLangkah(n) {
  langkah = n;
  lewat = 0;
  const p = panel[aktif];
  p.querySelectorAll('.langkah').forEach((b, i) => (i === n ? b.setAttribute('aria-current', 'step') : b.removeAttribute('aria-current')));
  p.querySelectorAll('picture').forEach((g, i) => {
    g.classList.toggle('tampil', i === n);
    g.toggleAttribute('aria-hidden', i !== n);
  });
  gambarKemajuan();
}
function keTab(n, fokus) {
  aktif = (n + tab.length) % tab.length;
  tab.forEach((t, i) => {
    t.setAttribute('aria-selected', i === aktif);
    t.tabIndex = i === aktif ? 0 : -1;
    panel[i].hidden = i !== aktif;
  });
  muatGambar(panel[aktif]);
  muatGambar(panel[(aktif + 1) % tab.length]);
  letakPenanda();
  keLangkah(0);
  if (fokus) tab[aktif].focus({ preventScroll: true });
  const t = tab[aktif];
  const bar = tur.querySelector('.tur-bar');
  if (bar.scrollWidth > bar.clientWidth) {
    bar.scrollTo({ left: t.offsetLeft - 24, behavior: kurangiGerak.matches ? 'auto' : 'smooth' });
  }
}
function aturJeda(nilai) {
  jeda = nilai;
  tur.classList.toggle('dijeda', jeda);
  tombolJeda.querySelector('span').textContent = jeda ? 'Putar' : 'Jeda';
}
function detak(kini) {
  const selisih = Math.min(100, kini - terakhir);
  terakhir = kini;
  if (!tampak) return;
  if (!jeda) {
    lewat += selisih;
    if (lewat >= LANGKAH) langkah < 3 ? keLangkah(langkah + 1) : keTab(aktif + 1);
    gambarKemajuan();
  }
  requestAnimationFrame(detak);
}
tab.forEach((t, i) => t.addEventListener('click', () => keTab(i)));
daftarTab.addEventListener('keydown', (e) => {
  const tujuan = { ArrowRight: aktif + 1, ArrowLeft: aktif - 1, Home: 0, End: tab.length - 1 }[e.key];
  if (tujuan === undefined) return;
  e.preventDefault();
  keTab(tujuan, true);
});
panel.forEach((p) => p.querySelectorAll('.langkah').forEach((b, i) => b.addEventListener('click', () => {
  aturJeda(true);
  keLangkah(i);
})));
tombolJeda.addEventListener('click', () => aturJeda(!jeda));
new IntersectionObserver(([d]) => {
  const tadi = tampak;
  tampak = d.isIntersecting;
  if (tampak && !tadi) {
    muatGambar(panel[(aktif + 1) % tab.length]);
    terakhir = performance.now();
    requestAnimationFrame(detak);
  }
}, { threshold: 0.15 }).observe(tur);
new ResizeObserver(letakPenanda).observe(daftarTab);
aturJeda(jeda);
keLangkah(0);
tur.classList.add('siap');

// Titik penunjuk kartu pemasangan di layar sempit.
const geser = document.querySelector('[data-geser]');
const titik = [...document.querySelectorAll('.titik-geser i')];
geser.addEventListener('scroll', () => {
  const maks = geser.scrollWidth - geser.clientWidth;
  const n = Math.round((geser.scrollLeft / maks) * (titik.length - 1));
  titik.forEach((t, i) => t.classList.toggle('kini', i === n));
}, { passive: true });
