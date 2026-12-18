//! Kumpulan ikon vektor SVG yang diporting dari `src/lib/components/Icon.svelte`.

use rune::Icon;

pub static CASHIER: Icon = Icon {
    name: "fc-cashier",
    view: 24.0,
    body: r#"<rect x="2" y="4" width="20" height="16" rx="2" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M2 10h20M6 15h4M14 15h4" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static HISTORY: Icon = Icon {
    name: "fc-history",
    view: 24.0,
    body: r#"<path d="M3 12a9 9 0 1 0 3-6.7L3 8M3 3v5h5M12 7v5l3 2" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static SERVICES: Icon = Icon {
    name: "fc-services",
    view: 24.0,
    body: r#"<path d="M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="7" cy="7" r="1.5" stroke="currentColor" stroke-width="1.8" fill="none"/>"#,
};

pub static STOCK: Icon = Icon {
    name: "fc-stock",
    view: 24.0,
    body: r#"<path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3.3 7L12 12L20.7 7M12 22V12" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static REPORT: Icon = Icon {
    name: "fc-report",
    view: 24.0,
    body: r#"<path d="M3 3v18h18M18 17V9M13 17V5M8 17v-3" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static SETTINGS: Icon = Icon {
    name: "fc-settings",
    view: 24.0,
    body: r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.8" fill="none"/>"#,
};

pub static MONITOR: Icon = Icon {
    name: "fc-monitor",
    view: 24.0,
    body: r#"<rect x="2" y="3" width="20" height="14" rx="2" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/><line x1="8" y1="21" x2="16" y2="21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/><line x1="12" y1="17" x2="12" y2="21" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static SUN: Icon = Icon {
    name: "fc-sun",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="4" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

pub static MOON: Icon = Icon {
    name: "fc-moon",
    view: 24.0,
    body: r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static SEARCH: Icon = Icon {
    name: "fc-search",
    view: 24.0,
    body: r#"<circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M21 21l-4.3-4.3" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static PLUS: Icon = Icon {
    name: "fc-plus",
    view: 24.0,
    body: r#"<path d="M12 5v14M5 12h14" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static MINUS: Icon = Icon {
    name: "fc-minus",
    view: 24.0,
    body: r#"<path d="M5 12h14" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static TRASH: Icon = Icon {
    name: "fc-trash",
    view: 24.0,
    body: r#"<path d="M3 6h18M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static EDIT: Icon = Icon {
    name: "fc-edit",
    view: 24.0,
    body: r#"<path d="M17 3a2.85 2.83 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5Z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static CHECK: Icon = Icon {
    name: "fc-check",
    view: 24.0,
    body: r#"<path d="M20 6L9 17l-5-5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ALERT: Icon = Icon {
    name: "fc-alert",
    view: 24.0,
    body: r#"<path d="M21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M12 9v4M12 17h.01" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static CLOSE: Icon = Icon {
    name: "fc-close",
    view: 24.0,
    body: r#"<path d="M18 6L6 18M6 6l12 12" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static REFRESH: Icon = Icon {
    name: "fc-refresh",
    view: 24.0,
    body: r#"<path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8M3 3v5h5M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16M16 16h5v5" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ARROW_DOWN: Icon = Icon {
    name: "fc-arrow-down",
    view: 24.0,
    body: r#"<path d="M12 5v14M19 12l-7 7-7-7" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static ARROW_UP: Icon = Icon {
    name: "fc-arrow-up",
    view: 24.0,
    body: r#"<path d="M12 19V5M5 12l7-7 7 7" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static DOWNLOAD: Icon = Icon {
    name: "fc-download",
    view: 24.0,
    body: r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static UPLOAD: Icon = Icon {
    name: "fc-upload",
    view: 24.0,
    body: r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M17 8l-5-5-5 5M12 3v12" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static DATABASE: Icon = Icon {
    name: "fc-database",
    view: 24.0,
    body: r#"<ellipse cx="12" cy="5" rx="9" ry="3" stroke="currentColor" stroke-width="1.8" fill="none"/><path d="M3 5v14a9 3 0 0 0 18 0V5M3 12a9 3 0 0 0 18 0" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static CLOUD: Icon = Icon {
    name: "fc-cloud",
    view: 24.0,
    body: r#"<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static LOGOUT: Icon = Icon {
    name: "fc-logout",
    view: 24.0,
    body: r#"<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static INBOX: Icon = Icon {
    name: "fc-inbox",
    view: 24.0,
    body: r#"<path d="M22 12h-6l-2 3h-4l-2-3H2M5.45 5.11L2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static CHEVRON_DOWN: Icon = Icon {
    name: "fc-chevron-down",
    view: 24.0,
    body: r#"<path d="M6 9l6 6 6-6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static CHEVRON_RIGHT: Icon = Icon {
    name: "fc-chevron-right",
    view: 24.0,
    body: r#"<path d="M9 6l6 6-6 6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static APPS_GRID: Icon = Icon {
    name: "fc-apps-grid",
    view: 24.0,
    body: r#"<rect x="3" y="3" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="9.75" y="3" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="16.5" y="3" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="3" y="9.75" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="9.75" y="9.75" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="16.5" y="9.75" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="3" y="16.5" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="9.75" y="16.5" width="4.5" height="4.5" rx="1" fill="currentColor"/><rect x="16.5" y="16.5" width="4.5" height="4.5" rx="1" fill="currentColor"/>"#,
};

pub static TRANSFER: Icon = Icon {
    name: "fc-transfer",
    view: 24.0,
    body: r#"<path d="M8 3L4 7l4 4M4 7h16M16 21l4-4-4-4M20 17H4" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};
pub static TILE_CASHIER: Icon = Icon {
    name: "fc-tile-cashier",
    view: 24.0,
    body: r#"<rect x="2.5" y="4.5" width="19" height="15" rx="2.5" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M2.5 9.5h19" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/><rect x="5.5" y="13.5" width="5" height="2.4" rx="1" fill="currentColor"/><rect x="13.5" y="13.5" width="5" height="2.4" rx="1" fill="currentColor"/>"#,
};

pub static TILE_HISTORY: Icon = Icon {
    name: "fc-tile-history",
    view: 24.0,
    body: r#"<path d="M3.5 12a8.5 8.5 0 1 0 2.7-6.2L3.5 8.5" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3.2 3.2v5.3h5.3" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M12 7.5v4.8l3.2 2" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static TILE_SERVICES: Icon = Icon {
    name: "fc-tile-services",
    view: 24.0,
    body: r#"<path d="M20.3 13.3l-7 7a2.1 2.1 0 0 1-3 0L2.5 12.5V2.5h10l7.8 7.8a2.1 2.1 0 0 1 0 3z" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="7.5" cy="7.5" r="1.75" fill="currentColor"/>"#,
};

pub static TILE_STOCK: Icon = Icon {
    name: "fc-tile-stock",
    view: 24.0,
    body: r#"<path d="M20.5 8.2a2 2 0 0 0-1-1.73l-6.5-3.75a2 2 0 0 0-2 0L4.5 6.47a2 2 0 0 0-1 1.73v7.6a2 2 0 0 0 1 1.73l6.5 3.75a2 2 0 0 0 2 0l6.5-3.75a2 2 0 0 0 1-1.73Z" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><path d="M3.8 7.2L12 12l8.2-4.8M12 21.5V12" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static TILE_REPORT: Icon = Icon {
    name: "fc-tile-report",
    view: 24.0,
    body: r#"<path d="M3.5 3.5v17h17" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><rect x="7" y="12.5" width="2.8" height="5" rx="1.1" fill="currentColor"/><rect x="11.8" y="6" width="2.8" height="11.5" rx="1.1" fill="currentColor"/><rect x="16.6" y="9" width="2.8" height="8.5" rx="1.1" fill="currentColor"/>"#,
};

pub static TILE_SETTINGS: Icon = Icon {
    name: "fc-tile-settings",
    view: 24.0,
    body: r#"<path d="M12.22 2.5h-.44a1.9 1.9 0 0 0-1.9 1.9v.17a1.9 1.9 0 0 1-.95 1.65l-.41.24a1.9 1.9 0 0 1-1.9 0l-.14-.08a1.9 1.9 0 0 0-2.6.7l-.21.36a1.9 1.9 0 0 0 .7 2.6l.14.09a1.9 1.9 0 0 1 .95 1.64v.48a1.9 1.9 0 0 1-.95 1.66l-.14.08a1.9 1.9 0 0 0-.7 2.6l.21.36a1.9 1.9 0 0 0 2.6.7l.14-.08a1.9 1.9 0 0 1 1.9 0l.41.24a1.9 1.9 0 0 1 .95 1.65v.17a1.9 1.9 0 0 0 1.9 1.9h.44a1.9 1.9 0 0 0 1.9-1.9v-.17a1.9 1.9 0 0 1 .95-1.65l.41-.24a1.9 1.9 0 0 1 1.9 0l.14.08a1.9 1.9 0 0 0 2.6-.7l.21-.37a1.9 1.9 0 0 0-.7-2.6l-.14-.08a1.9 1.9 0 0 1-.95-1.65v-.48a1.9 1.9 0 0 1 .95-1.65l.14-.08a1.9 1.9 0 0 0 .7-2.6l-.21-.36a1.9 1.9 0 0 0-2.6-.7l-.14.08a1.9 1.9 0 0 1-1.9 0l-.41-.24a1.9 1.9 0 0 1-.95-1.65V4.4a1.9 1.9 0 0 0-1.9-1.9z" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="2.1" fill="none"/>"#,
};
