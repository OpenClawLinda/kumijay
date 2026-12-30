// Builds dist/: the panel as one page. `kumi serve --ui` serves dist/index.html at / and everything
// under dist/assets/ at /assets/*, so the output is the site: one script, one stylesheet, no CDN and
// nothing to fetch outside 127.0.0.1:<port>. The bundle is committed with its SHA-256, so a review can
// tell the built page apart from a rebuild that changed it. dist/device.html is the same panel in the page a device opens.
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
if (!existsSync(join(here, "node_modules", "esbuild"))) {
  console.error("esbuild isn't installed (crates/kumi/ui/node_modules/esbuild); run `npm install` here first.");
  process.exit(1);
}
const { build } = await import("esbuild");

const dist = join(here, "dist");
const assets = join(dist, "assets");
rmSync(dist, { recursive: true, force: true });
mkdirSync(assets, { recursive: true });

copyFileSync(join(here, "index.html"), join(dist, "index.html"));
copyFileSync(join(here, "style.css"), join(assets, "style.css"));

const outfile = join(assets, "app.js");
await build({
  entryPoints: [join(here, "src", "main.ts")],
  outfile,
  bundle: true,
  format: "iife",
  platform: "browser",
  target: ["es2020"],
  charset: "utf8",
  minify: false,
  legalComments: "none",
  sourcesContent: false,
  logLevel: "info",
});

// The page the panel's device reads while Kumi serves it: the waiting page with the panel in it, whole, since a file may
// fetch nothing. It is kept in a template, where nothing runs or shows until the page opens it. Kumi fills in the port.
const script = readFileSync(outfile, "utf8");
const style = readFileSync(join(here, "style.css"), "utf8");
const waiting = readFileSync(join(here, "..", "src", "serve", "ui", "waiting.html"), "utf8");
const own = waiting.match(/<script>([^]*?)<\/script>/)[1];
const panel = readFileSync(join(here, "index.html"), "utf8").match(/<body>\n([^]*?)\s*<script [^>]*><\/script>\s*<\/body>/)[1];
if (/<\/(script|style|template)/i.test(script + style)) throw new Error("the panel's script or style would end early inside a page");
const runs = [own, script].map((text) => `'sha256-${createHash("sha256").update(text).digest("base64")}'`).join(" ");
const policy =
  `default-src 'none'; script-src ${runs}; style-src 'unsafe-inline'; ` +
  "img-src http://127.0.0.1:__PORT__ data: blob:; connect-src ws://127.0.0.1:__PORT__; base-uri 'none'; form-action 'none'";
const put = (page, before, text) => {
  const [first, rest, more] = page.split(before);
  if (rest === undefined || more !== undefined) throw new Error(`waiting.html has to have one ${before}`);
  return first + text + before + rest;
};
let device = put(waiting, '    <meta name="viewport"', `    <meta http-equiv="Content-Security-Policy" content="${policy}" />\n`);
device = put(device, "  </body>", `    <template id="kumi-panel">\n<style>${style}</style>\n${panel}\n<script>${script}</script>\n    </template>\n`);
writeFileSync(join(dist, "device.html"), device);

const sha = createHash("sha256").update(readFileSync(outfile)).digest("hex");
writeFileSync(join(assets, "app.js.sha256"), `${sha}  app.js\n`);
console.log(`dist/assets/app.js ${sha}`);
