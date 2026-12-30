// Check every page of dist-tools/, the site for s.conao3.com/tools/ritsulint/.
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const origin = "https://s.conao3.com";
const base = "/tools/ritsulint/";
const dist = new URL("../dist-tools/", import.meta.url).pathname;
const read = (file) => readFileSync(join(dist, file), "utf8");
const names = readdirSync(dist, { recursive: true });
const pages = names.filter((name) => name.endsWith(".html"));
const seen = { title: new Map(), description: new Map(), canonical: new Map(), h1: new Map() };
const banned = /[\u00b7\u30fb\u2014]|&(mdash|middot);/;

function one(html, pattern, file) {
  const found = [...html.matchAll(pattern)].map((match) => match[1]);
  assert.equal(found.length, 1, `${file}: ${pattern} matches ${found.length} times`);
  assert.ok(found[0], `${file}: ${pattern} is empty`);
  return found[0];
}
function assertFile(url, file) {
  assert.ok(url.startsWith(base), `${file} refers to ${url}`);
  const path = url.slice(base.length).replace(/[?#].*$/, "");
  const target = path === "" || path.endsWith("/") ? `${path}index.html` : path;
  assert.ok(existsSync(join(dist, target)), `${file} refers to missing ${url}`);
}
/** `html` without the elements that quote a law, which keep the law's own characters. */
function ownText(html, file) {
  let out = "";
  let at = 0;
  for (;;) {
    const start = html.slice(at).search(/<(\w+)[^>]* data-law-text=""|<(\w+) data-law-text=""/);
    if (start < 0) return out + html.slice(at);
    out += html.slice(at, at + start);
    const from = at + start;
    const name = /^<(\w+)/.exec(html.slice(from))[1];
    const tags = new RegExp(`<(/?)${name}\\b[^>]*>`, "g");
    tags.lastIndex = from;
    let depth = 0;
    do {
      const tag = tags.exec(html);
      assert.ok(tag, `${file}: unclosed law text`);
      depth += tag[1] === "/" ? -1 : 1;
    } while (depth > 0);
    at = tags.lastIndex;
  }
}

let links = 0;
let quoted = 0;
for (const name of names.filter((file) => /\.(html|xml|txt)$/.test(file) || file === "_headers")) {
  const text = read(name);
  if (name.endsWith(".html") && banned.test(text)) quoted++;
  const own = name.endsWith(".html") ? ownText(text, name) : text;
  const at = own.search(banned);
  assert.ok(at < 0, `${name} has a banned symbol: ${own.slice(at - 40, at + 40)}`);
  assert.ok(!text.includes("ritsulint.conao3.com"), `${name} refers to the other site`);
}
for (const file of pages) {
  const html = read(file);
  for (const [, url] of html.matchAll(/\s(?:href|src)="(\/[^"]*)"/g)) {
    assertFile(url, file);
    links++;
  }
  if (file === "404.html") {
    assert.match(html, /<meta name="robots" content="noindex" \/>/);
    assert.ok(!html.includes("adsbygoogle"), "404.html has no adsbygoogle");
    assert.ok(!html.includes("ca-pub-"), "404.html has no ad client");
    continue;
  }
  assert.equal(
    one(html, /<meta name="google-adsense-account" content="(ca-pub-6967466971667895)" \/>/g, file),
    "ca-pub-6967466971667895",
  );
  assert.equal(
    one(
      html,
      /(<script async src="https:\/\/pagead2\.googlesyndication\.com\/pagead\/js\/adsbygoogle\.js\?client=ca-pub-6967466971667895" crossorigin="anonymous"><\/script>)/g,
      file,
    ),
    '<script async src="https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client=ca-pub-6967466971667895" crossorigin="anonymous"></script>',
  );
  assert.equal(one(html, /data-ad-slot="(7693682673)"/g, file), "7693682673");
  assert.equal(one(html, />\s*(広告)\s*</g, file), "広告");
  assert.equal(
    one(html, /href="(https:\/\/s\.conao3\.com\/ja\/privacy\/)"/g, file),
    "https://s.conao3.com/ja/privacy/",
  );
  const url = origin + base + file.replace(/index\.html$/, "");
  const head = html.slice(0, html.indexOf("</head>"));
  assert.match(html, /<html lang="ja">/);
  assert.equal(one(head, /<meta property="og:url" content="([^"]*)"/g, file), url);
  const image = one(head, /<meta property="og:image" content="([^"]*)"/g, file);
  assertFile(image.slice(origin.length), file);
  for (const [key, pattern] of [
    ["title", /<title>([^<]*)<\/title>/g],
    ["description", /<meta name="description" content="([^"]*)"/g],
    ["canonical", /<link rel="canonical" href="([^"]*)"/g],
    ["h1", /<h1[^>]*>([\s\S]*?)<\/h1>/g],
  ]) {
    const value = one(html, pattern, file);
    assert.ok(!seen[key].has(value), `${file} and ${seen[key].get(value)} share a ${key}`);
    seen[key].set(value, file);
  }
  assert.equal([...seen.canonical].at(-1)[0], url);
  const json = JSON.parse(one(head, /<script type="application\/ld\+json">([\s\S]*?)<\/script>/g, file));
  const types = json["@graph"].map((node) => node["@type"]);
  for (const type of ["WebPage", "BreadcrumbList", "Person"]) assert.ok(types.includes(type), file);
  assert.match(html, /<footer[\s\S]*https:\/\/s\.conao3\.com\/blog\/2026\/2a0865[\s\S]*<\/footer>/);
  assert.equal(/<script type="module"/.test(html), file === "index.html", `${file}: module script`);
  if (file !== "index.html") assert.match(html, /href="https:\/\/laws\.e-gov\.go\.jp\/law\/\w+\/\d{8}_/);
}

const listed = [...read("sitemap.xml").matchAll(/<loc>([^<]*)<\/loc>/g)].map((match) => match[1]);
assert.equal(new Set(listed).size, listed.length);
assert.deepEqual(new Set(listed), new Set(seen.canonical.keys()));
for (const url of listed)
  assert.ok(read("index.html").includes(`href="${url.slice(origin.length)}"`), `the home page misses ${url}`);
assert.ok(!existsSync(join(dist, "robots.txt")), "robots.txt only counts at the host root");
for (const icon of ["favicon.svg", "favicon.ico", "apple-touch-icon.png"]) assertFile(base + icon, "check");
const rules = read("_headers")
  .split("\n")
  .filter((line) => /^\S/.test(line));
assert.ok(rules.length > 0 && rules.every((rule) => rule.startsWith(base)));
console.log(
  `${listed.length} pages and ${links} local links checked; ${quoted} pages quote a law that uses a middle dot`,
);
