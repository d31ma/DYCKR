import { escapeHtml } from "./layout.mjs";

const ERROR_PREFIXES = [
  { prefix: "KW", productId: "kwyckr" },
  { prefix: "KY", productId: "kyckr" },
  { prefix: "YC", productId: "yckr" },
  { prefix: "BY", productId: "byckr" },
];

export const PAGES = [
  { file: "index.html", key: "home", title: "YCKR, the hub for Vyckr tools", body: renderHome },
  { file: "tools.html", key: "tools", title: "Tools | YCKR", body: renderTools },
  { file: "command-line.html", key: "command-line", title: "Command line | YCKR", body: renderCommandLine },
];

export function productCards(site) {
  return site.products.map(renderProductCard).join("");
}

function renderProductCard(product) {
  return [
    '<article class="card">',
    `<p class="role">${escapeHtml(product.role)}</p>`,
    `<h3>${escapeHtml(product.name)}</h3>`,
    `<p>${escapeHtml(product.summary)}</p>`,
    `<p><a href="${escapeHtml(product.url)}">${escapeHtml(product.name)} on GitHub</a></p>`,
    "</article>",
  ].join("");
}

function renderHome(site) {
  return [
    '<section class="hero">',
    '<div class="wrap">',
    `<p class="eyebrow">${escapeHtml(site.owner)}</p>`,
    `<h1>YCKR is the hub for all Vyckr tools.</h1>`,
    "<p class=\"lead\">YCKR holds the <code>yckr</code> launcher and the shared YCKR code. The launcher starts the product engine you choose with a product flag: <code>--kw</code>, <code>--k</code> or <code>--b</code>.</p>",
    '<p class="actions"><a class="button" href="command-line.html">Use the command line</a> <a class="button secondary" href="tools.html">See the tools</a></p>',
    "</div>",
    "</section>",
    '<section class="wrap">',
    "<h2>The tools</h2>",
    '<div class="grid">',
    productCards(site),
    "</div>",
    "</section>",
  ].join("");
}

function renderTools(site) {
  return [
    '<section class="wrap">',
    "<h1>Tools</h1>",
    "<p class=\"lead\">YCKR is the hub. Each tool below is its own product, with its own repository.</p>",
    '<div class="grid">',
    productCards(site),
    "</div>",
    "<h2>Error code prefixes</h2>",
    "<p>Every error code starts with the prefix of the product that reports it. The four digits after the prefix do not change.</p>",
    renderPrefixTable(site),
    "</section>",
  ].join("");
}

function renderPrefixTable(site) {
  const rows = ERROR_PREFIXES.map((entry) => renderPrefixRow(site, entry)).join("");
  return [
    '<table class="plain">',
    "<thead><tr><th>Prefix</th><th>Product</th></tr></thead>",
    `<tbody>${rows}</tbody>`,
    "</table>",
  ].join("");
}

function renderPrefixRow(site, entry) {
  const name = productName(site, entry.productId);
  return `<tr><td><code>${escapeHtml(entry.prefix)}</code></td><td>${escapeHtml(name)}</td></tr>`;
}

function productName(site, productId) {
  const product = site.products.find((item) => item.id === productId);
  return product ? product.name : site.siteName;
}

function renderCommandLine() {
  return [
    '<section class="wrap">',
    "<h1>Command line</h1>",
    "<p class=\"lead\">The <code>yckr</code> launcher runs a product engine. Choose the product with a flag.</p>",
    "<h2>Product flags</h2>",
    '<table class="plain">',
    "<thead><tr><th>Flag</th><th>Product</th></tr></thead>",
    "<tbody>",
    "<tr><td><code>--kw</code></td><td>KWYCKR, the frontend</td></tr>",
    "<tr><td><code>--k</code></td><td>KYCKR, the backend</td></tr>",
    "<tr><td><code>--b</code></td><td>BYCKR, the storage</td></tr>",
    "</tbody>",
    "</table>",
    "<h2>Examples</h2>",
    '<pre><code>yckr --kw serve .\nyckr --k serve .\nyckr --b version</code></pre>',
    "<h2>Pick a version</h2>",
    "<p>Add <code>--kw-version</code>, <code>--k-version</code> or <code>--b-version</code> with a version number to choose a product version. Replace <code>&lt;version&gt;</code> with the version you want. If you do not, <code>yckr</code> reads the version from the project's <code>yckr.lock</code>.</p>",
    '<pre><code>yckr --kw --kw-version &lt;version&gt; doctor .</code></pre>',
    "<h2>Notes</h2>",
    "<ul>",
    "<li>Each command starts with one product flag: <code>--kw</code> for KWYCKR, <code>--k</code> for KYCKR or <code>--b</code> for BYCKR.</li>",
    "<li><code>serve</code> keeps running until you stop it. The launcher supervises it.</li>",
    "<li>Add <code>--quiet</code> to skip the version line that the launcher prints when it starts a product.</li>",
    "</ul>",
    "</section>",
  ].join("");
}
