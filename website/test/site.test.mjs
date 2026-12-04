import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, readFile, readdir, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { buildSite, loadConfig } from "../scripts/build-site.mjs";
import { PAGES } from "../src/pages.mjs";

const SITE_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CONFIG_FILE = path.join(SITE_ROOT, "site.config.json");
const OLD_NAME_PATTERN = /\b(tachyon|tac|yon)\b/i;
const LOCAL_LINK_PATTERN = /href="([^"#:]+)"/g;

const state = {
  outputDirectory: "",
  site: null,
  files: new Map(),
};

before(async () => {
  state.outputDirectory = await mkdtemp(path.join(tmpdir(), "yckr-site-"));
  state.site = await loadConfig(CONFIG_FILE);
  await buildSite(state.outputDirectory, CONFIG_FILE);
  state.files = await readTextFiles(state.outputDirectory);
});

after(async () => {
  await rm(state.outputDirectory, { recursive: true, force: true });
});

async function readTextFiles(directory) {
  const names = await readdir(directory);
  const entries = await Promise.all(
    names.map(async (name) => [name, await readFile(path.join(directory, name), "utf8")]),
  );
  return new Map(entries);
}

function pageText(file) {
  return state.files.get(file) ?? "";
}

test("the build writes every page and the stylesheet", () => {
  for (const page of PAGES) {
    assert.ok(state.files.has(page.file), `missing ${page.file}`);
  }
  assert.ok(state.files.has("styles.css"));
});

test("the home page says YCKR is the hub for all Vyckr tools", () => {
  assert.match(pageText("index.html"), /YCKR is the hub for all Vyckr tools\./);
});

test("each product has a link on the home page", () => {
  for (const product of state.site.products) {
    assert.ok(pageText("index.html").includes(`href="${product.url}"`), product.name);
  }
});

test("each product has a link on the tools page", () => {
  for (const product of state.site.products) {
    assert.ok(pageText("tools.html").includes(`href="${product.url}"`), product.name);
  }
});

test("the repository link appears on every page", () => {
  for (const page of PAGES) {
    assert.ok(pageText(page.file).includes(`href="${state.site.repository}"`), page.file);
  }
});

test("the product links use https", () => {
  for (const product of state.site.products) {
    assert.match(product.url, /^https:\/\//, product.name);
  }
});

test("no page names the old products", () => {
  for (const [name, text] of state.files) {
    assert.doesNotMatch(text, OLD_NAME_PATTERN, name);
  }
});

test("every local link points to a built file", () => {
  for (const [name, text] of state.files) {
    assert.deepEqual(missingLinks(name, text), [], name);
  }
});

function missingLinks(name, text) {
  const targets = [...text.matchAll(LOCAL_LINK_PATTERN)].map((match) => match[1]);
  return targets.filter((target) => !state.files.has(target));
}

const RETIRED_COMMAND_PATTERN = /\b(ty|fylo)\b/i;
const CODE_BLOCK_PATTERN = /<pre><code>([\s\S]*?)<\/code><\/pre>/g;
const YCKR_COMMAND_PATTERN = /^yckr --(kw|k|b) /;
const SCRIPT_OR_STYLE_PATTERN = /<(script|style)[\s\S]*?<\/\1>/gi;

function visibleText(html) {
  return html.replace(SCRIPT_OR_STYLE_PATTERN, " ").replace(/<[^>]+>/g, " ");
}

function codeLines(html) {
  const blocks = [...html.matchAll(CODE_BLOCK_PATTERN)].map((match) => match[1]);
  return blocks.flatMap((block) => block.split("\n")).map(decodeEntities);
}

function decodeEntities(text) {
  return text.replaceAll("&lt;", "<").replaceAll("&gt;", ">").replaceAll("&amp;", "&");
}

test("no visible text names a ty or fylo command", () => {
  for (const page of PAGES) {
    assert.doesNotMatch(visibleText(pageText(page.file)), RETIRED_COMMAND_PATTERN, page.file);
  }
});

test("every yckr command in a code block starts with --kw, --k or --b", () => {
  for (const page of PAGES) {
    const commands = codeLines(pageText(page.file)).filter((line) => line.startsWith("yckr"));
    for (const command of commands) {
      assert.match(command, YCKR_COMMAND_PATTERN, `${page.file}: ${command}`);
    }
  }
});

const CONTRAST_PAIRS = [
  ["text", "bg"],
  ["text", "surface"],
  ["muted", "bg"],
  ["muted", "surface"],
  ["accent", "bg"],
  ["accent", "surface"],
  ["accent-text", "accent"],
  ["focus", "bg"],
  ["focus", "surface"],
  ["hero-text", "hero-bg"],
  ["hero-muted", "hero-bg"],
  ["hero-accent", "hero-bg"],
  ["hero-bg", "hero-accent"],
];

const THEME_NAMES = ["light", "dark", "dark-attribute"];

test("the stylesheet defines the light, dark and forced-dark colour tokens", () => {
  const themes = parseThemes(pageText("styles.css"));
  for (const theme of THEME_NAMES) {
    assert.ok(themes[theme], theme);
    assert.ok(Object.keys(themes[theme]).length > 0, theme);
  }
});

for (const theme of THEME_NAMES) {
  test(`every text colour pair meets WCAG AA contrast in the ${theme} theme`, () => {
    const tokens = parseThemes(pageText("styles.css"))[theme];
    for (const [foreground, background] of CONTRAST_PAIRS) {
      const ratio = contrastRatio(tokens[foreground], tokens[background]);
      assert.ok(ratio >= 4.5, `${foreground} on ${background}: ${ratio.toFixed(2)}`);
    }
  });
}

test("every link and button has a visible focus style", () => {
  assert.match(pageText("styles.css"), /a:focus-visible\s*\{[^}]*outline:\s*3px solid var\(--color-focus\)/);
});

const RULE_PATTERN = /([^{}]+)\{([^{}]*)\}/g;
const TOKEN_PATTERN = /--color-([a-z-]+):\s*(#[0-9a-fA-F]{6})\s*;/g;

function parseThemes(css) {
  const themes = { light: {}, dark: {}, "dark-attribute": {} };
  for (const [, selector, body] of css.matchAll(RULE_PATTERN)) {
    const tokens = parseTokens(body);
    if (selector.trim() === ":root") {
      themes.light = { ...themes.light, ...tokens };
    } else if (selector.includes(":not(")) {
      themes.dark = { ...themes.dark, ...tokens };
    } else if (selector.includes('[data-theme="dark"]')) {
      themes["dark-attribute"] = { ...themes["dark-attribute"], ...tokens };
    }
  }
  return themes;
}

function parseTokens(body) {
  const tokens = {};
  for (const [, name, value] of body.matchAll(TOKEN_PATTERN)) {
    tokens[name] = value;
  }
  return tokens;
}

function contrastRatio(first, second) {
  const lighter = Math.max(relativeLuminance(first), relativeLuminance(second));
  const darker = Math.min(relativeLuminance(first), relativeLuminance(second));
  return (lighter + 0.05) / (darker + 0.05);
}

function relativeLuminance(hex) {
  const channels = [1, 3, 5].map((offset) => channelValue(hex.slice(offset, offset + 2)));
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}

function channelValue(pair) {
  const value = parseInt(pair, 16) / 255;
  return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
}
