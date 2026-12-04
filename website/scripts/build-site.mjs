import { copyFile, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { renderLayout } from "../src/layout.mjs";
import { PAGES } from "../src/pages.mjs";

const SITE_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CONFIG_FILE = path.join(SITE_ROOT, "site.config.json");
const STYLE_FILE = path.join(SITE_ROOT, "src", "styles.css");
const DEFAULT_OUTPUT = path.join(SITE_ROOT, "dist");

export async function loadConfig(configFile = CONFIG_FILE) {
  return JSON.parse(await readFile(configFile, "utf8"));
}

export async function buildSite(outputDirectory = DEFAULT_OUTPUT, configFile = CONFIG_FILE) {
  const site = await loadConfig(configFile);
  await rm(outputDirectory, { recursive: true, force: true });
  await mkdir(outputDirectory, { recursive: true });
  await writePages(site, outputDirectory);
  await copyFile(STYLE_FILE, path.join(outputDirectory, "styles.css"));
  return PAGES.map((page) => page.file);
}

async function writePages(site, outputDirectory) {
  for (const page of PAGES) {
    const html = renderLayout(site, page, page.body(site));
    await writeFile(path.join(outputDirectory, page.file), html, "utf8");
  }
}

async function runFromCommandLine() {
  const files = await buildSite();
  console.log(`built ${files.length} pages and styles.css into ${DEFAULT_OUTPUT}`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  await runFromCommandLine();
}
