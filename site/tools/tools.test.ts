import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vite-plus/test";

import { report } from "../src/data";
import { readFilters } from "../src/format";
import { confirmedLaws, eGov, laws, related, snapshotDate } from "./laws";
import { isConfirmed, shownWarnings } from "./select";
import { BASE, ORIGIN, pages, renderLlms, renderSitemap } from "./seo";

const site = join(import.meta.dirname, "..");
const sources = ["src", "tools"].flatMap((directory) =>
  readdirSync(join(site, directory), { recursive: true })
    .map((name) => join(directory, String(name)))
    .filter((name) => /\.(tsx?|css|html)$/.test(name) || name.endsWith("_headers")),
);

describe("law pages", () => {
  it("covers every law with a confirmed mismatch", () => {
    const confirmed = new Set(report.Warnings.filter(isConfirmed).map((w) => w.LawId));
    expect(new Set(confirmedLaws.map((law) => law.LawId))).toEqual(confirmed);
    expect(laws.length).toBeGreaterThan(confirmed.size);
  });

  it("gives no page to a law with only low-confidence warnings", () => {
    for (const law of laws) expect(law.warnings.some((w) => w.Confidence !== "low")).toBe(true);
  });

  it("quotes the provisions as of the date of the warnings", () => {
    expect(snapshotDate).toBe(report.AsOf);
    for (const law of laws) {
      expect(law.LawNum).toMatch(/第.+号$/);
      expect(law.RevisionId.startsWith(`${law.LawId}_`)).toBe(true);
      for (const w of shownWarnings(law.warnings)) expect(law.Provisions[`${w.Id}/source`]).toBeDefined();
    }
  });

  it("links to the provision in the revision that was checked", () => {
    const law = laws.find((entry) => entry.LawId === "326CO0000000319");
    expect(law && eGov(law, law.Provisions["bd316ca07e22167f/source"]?.Anchor)).toMatch(
      /^https:\/\/laws\.e-gov\.go\.jp\/law\/326CO0000000319\/\d{8}_\w+#Mp-Ch_3-Se_3-At_13-Pr_7$/,
    );
  });

  it("relates only laws on the same subject", () => {
    for (const law of laws) for (const other of related(law)) expect(other).not.toBe(law);
    const act = laws.find((law) => law.title === "公職選挙法");
    expect(act && related(act)[0]?.title).toBe("公職選挙法施行令");
  });
});

describe("search metadata", () => {
  it("is distinct for each page and fits a search result", () => {
    for (const key of ["path", "title", "description", "heading"] as const)
      expect(new Set(pages.map((page) => page[key])).size).toBe(pages.length);
    for (const page of pages) {
      expect(page.path.startsWith(BASE)).toBe(true);
      expect(page.description.length, page.description).toBeLessThanOrEqual(130);
      expect(page.description.length, page.description).toBeGreaterThan(60);
    }
  });

  it("lists every page in the sitemap and llms.txt", () => {
    const sitemap = renderSitemap();
    const llms = renderLlms();
    for (const page of pages) {
      expect(sitemap).toContain(`<loc>${ORIGIN}${page.path}</loc>`);
      expect(llms).toContain(`(${ORIGIN}${page.path})`);
    }
  });
});

describe("text of the site", () => {
  it("does not use banned symbols", () => {
    for (const name of sources)
      expect(readFileSync(join(site, name), "utf8").match(/[\u00b7\u30fb\u2014]/g), name).toBeNull();
  });

  it("reads links made with the former labels", () => {
    expect(readFilters("?kind=%E6%94%BF%E4%BB%A4%E3%83%BB%E5%8B%85%E4%BB%A4").kind).toBe("政令、勅令");
  });
});
