const ESCAPES = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  "\"": "&quot;",
  "'": "&#39;",
};

const NAV_LINKS = [
  { file: "index.html", label: "Home", key: "home" },
  { file: "tools.html", label: "Tools", key: "tools" },
  { file: "command-line.html", label: "Command line", key: "command-line" },
];

export function escapeHtml(text) {
  return String(text).replace(/[&<>"']/g, (character) => ESCAPES[character]);
}

export function navLinks() {
  return NAV_LINKS;
}

export function renderLayout(site, page, body) {
  return [
    "<!doctype html>",
    '<html lang="en">',
    "<head>",
    '<meta charset="utf-8">',
    '<meta name="viewport" content="width=device-width, initial-scale=1">',
    `<title>${escapeHtml(page.title)}</title>`,
    `<meta name="description" content="${escapeHtml(site.tagline)}">`,
    '<link rel="stylesheet" href="styles.css">',
    "</head>",
    "<body>",
    renderHeader(site, page),
    `<main>${body}</main>`,
    renderFooter(site),
    "</body>",
    "</html>",
    "",
  ].join("\n");
}

function renderHeader(site, page) {
  const links = NAV_LINKS.map((link) => renderNavLink(link, page)).join("");
  return [
    '<header class="site-header">',
    '<div class="wrap header-row">',
    `<a class="brand" href="index.html"><span class="brand-mark" aria-hidden="true">${escapeHtml(site.siteName.slice(0, 2))}</span>${escapeHtml(site.siteName)}</a>`,
    `<nav aria-label="Main">${links}</nav>`,
    "</div>",
    "</header>",
  ].join("");
}

function renderNavLink(link, page) {
  const current = link.key === page.key ? ' aria-current="page"' : "";
  return `<a href="${link.file}"${current}>${escapeHtml(link.label)}</a>`;
}

function renderFooter(site) {
  return [
    '<footer class="site-footer">',
    '<div class="wrap">',
    `<p>${escapeHtml(site.siteName)} is part of ${escapeHtml(site.owner)}.</p>`,
    `<p><a href="${escapeHtml(site.repository)}">${escapeHtml(site.siteName)} on GitHub</a></p>`,
    "</div>",
    "</footer>",
  ].join("");
}
