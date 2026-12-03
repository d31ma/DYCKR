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
