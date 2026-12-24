import { describe, expect, it } from "vite-plus/test";

import { amendment, article, lawKind, originText, origins, provision, report } from "./data";
import { compare } from "./diff";
import {
  actual,
  bracket,
  decodeHashId,
  defaultFilters,
  kinds,
  matchesQuery,
  readFilters,
  withHashConfidence,
  writeFilters,
} from "./format";

describe("data files", () => {
  it("name the crate that gave the warnings", () => {
    expect(report.Generator.Version).toMatch(/^\d+\.\d+\.\d+$/);
    expect(report.Generator.Source).toMatch(/^[0-9a-f]{16}$/);
  });

  it("give origins of warnings only, and distinct IDs", () => {
    const ids = new Set(report.Warnings.map((w) => w.Id));
    expect(ids.size).toBe(report.Warnings.length);
    expect([...origins.keys()].filter((id) => !ids.has(id))).toEqual([]);
  });
});

describe("diff.compare", () => {
  it("highlights differing characters and marks outside context", () => {
    const res = compare("二十日", "期間は、三十日とする。");
    expect(res.quoted).toEqual([
      { text: "二", kind: "differs" },
      { text: "十日", kind: "same" },
    ]);
    expect(res.nearest).toEqual([
      { text: "期間は、", kind: "outside" },
      { text: "三", kind: "differs" },
      { text: "十日", kind: "same" },
      { text: "とする。", kind: "outside" },
    ]);
  });

  it("keeps surrogate pairs intact when high surrogates match", () => {
    // U+20B9F (\uD842\uDF9F) and U+20BB7 (\uD842\uDFB7) share high surrogate \uD842.
    const res = compare("𠮟責する", "𠮷野する");
    for (const piece of [...res.quoted, ...res.nearest]) {
      expect(piece.text.isWellFormed()).toBe(true);
    }
    expect(res.quoted).toEqual([
      { text: "𠮟責", kind: "differs" },
      { text: "する", kind: "same" },
    ]);
    expect(res.nearest).toEqual([
      { text: "𠮷野", kind: "differs" },
      { text: "する", kind: "same" },
    ]);
  });

  it("measures the 400-character limit in Unicode code points", () => {
    const base = "𠮟".repeat(399);
    const within = compare(`${base}甲`, `${base}乙`);
    expect(within.quoted.some((p) => p.kind === "differs")).toBe(true);

    const over = compare(`${"𠮟".repeat(400)}甲`, `${"𠮟".repeat(400)}乙`);
    expect(over.quoted).toEqual([{ text: `${"𠮟".repeat(400)}甲`, kind: "same" }]);
  });
});

describe("data helpers", () => {
  it("classifies 321CONSTITUTION as statute rather than cabinet order", () => {
    expect(lawKind("321CONSTITUTION")).toBe("法律");
    expect(lawKind("323AC0000000242")).toBe("法律");
    const cabinet = lawKind("326CO0000000319");
    expect(cabinet).not.toBe("法律");
    expect(lawKind("321IO0000000391")).toBe(cabinet);
    const ministerial = lawKind("325M50000100001");
    expect(ministerial).not.toBe("法律");
    expect(ministerial).not.toBe(cabinet);
  });

  it("formats amendments and origin text without misclassifying CONSTITUTION", () => {
    expect(amendment("321CONSTITUTION")).toBe("日本国憲法");
    expect(amendment("501AC0000000001")).toBe("令和元年法律第1号");
    expect(amendment("326CO0000000319")).toBe("昭和26年政令第319号");
    expect(amendment("321IO0000000391")).toBe("昭和21年勅令第391号");
    expect(amendment("325AC1000000202")).toBe("昭和25年法律第202号");
    expect(amendment("507M60000100012")).toBe("令和7年の省令または規則第12号");

    expect(
      originText({
        Id: "abc",
        FirstRevisionId: "321CONSTITUTION_19470503_000000000000000",
        Kind: "enacted",
      }),
    ).toBe("この警告は制定時 (1947年5月3日施行) から出ています。");
    expect(
      originText({
        Id: "def",
        FirstRevisionId: "323AC0000000242_20260101_508AC0000000001",
        Kind: "target-changed",
      }),
    ).toContain("2026年1月1日施行の版 (令和8年法律第1号) から出ています。この改正で");
  });

  it("formats article and provision labels", () => {
    expect(article("")).toBe("本則");
    expect(article("2_3")).toBe("第2条の3");
    expect(provision({ Article: "", Paragraph: 2 })).toBe("第2項");
    expect(provision({ Article: "3_2", Paragraph: 1 })).toBe("第3条の2第1項");
  });
});

describe("format helpers", () => {
  it("translates Rust actual() and bracket() diagnostic strings", () => {
    expect(actual("1/2: 3 items, item 1 of them")).toBe(
      "第1条第2項は3号までで、この参照は1番目の号にあります",
    );
    expect(actual("2_3/1: 4 items")).toBe("第2条の3第1項は4号までです");
    expect(actual(": 2 paragraphs")).toBe("本則は2項までです");
    expect(actual("5: 3 paragraphs")).toBe("第5条は3項までです");
    expect(actual("unrecognized")).toBe("unrecognized");

    expect(bracket("（ not closed")).toBe("「（」が閉じていません");
    expect(bracket("」 without 「")).toBe("「」」に対応する「「」がありません");
    expect(bracket("other")).toBe("other");
  });

  it("reads and writes URL filter query strings", () => {
    expect(readFilters("")).toEqual(defaultFilters);
    expect(writeFilters(defaultFilters)).toBe("");

    const parsed = readFilters(`?c=low,high&rule=brackets&kind=${encodeURIComponent(kinds[2] ?? "")}&q=施行`);
    expect(parsed).toEqual({
      query: "施行",
      shown: ["high", "low"],
      kind: kinds[2],
      rule: "brackets",
    });
    expect(readFilters(writeFilters(parsed))).toEqual(parsed);

    const fallback = readFilters("?rule=unknown&kind=invalid");
    expect(fallback.rule).toBe("すべて");
    expect(fallback.kind).toBe("すべて");
  });

  it("includes hidden warning confidence when referenced by URL hash", () => {
    const warnings = [
      { Id: "high01", Confidence: "high" as const },
      { Id: "low99", Confidence: "low" as const },
    ];
    expect(withHashConfidence(defaultFilters, "#low99", warnings).shown).toEqual(["high", "medium", "low"]);
    expect(withHashConfidence(defaultFilters, "#high01", warnings)).toBe(defaultFilters);
    expect(withHashConfidence(defaultFilters, "#missing", warnings)).toBe(defaultFilters);
    expect(decodeHashId("#%E0%A4%A")).toBe("");
  });

  it("matches search queries against LawTitle, TargetLawTitle, LawId, Quoted, and Id prefix", () => {
    const w = {
      Id: "fa35df155b0d295e",
      LawId: "323AC0000000242",
      LawTitle: "医療法",
      TargetLawTitle: "地域保健法",
      Quoted: "保健所長",
    };
    expect(matchesQuery(w, "")).toBe(true);
    expect(matchesQuery(w, "医療")).toBe(true);
    expect(matchesQuery(w, "地域保健")).toBe(true);
    expect(matchesQuery(w, "323AC0000000242")).toBe(true);
    expect(matchesQuery(w, "保健所長")).toBe(true);
    expect(matchesQuery(w, "fa35df")).toBe(true);
    expect(matchesQuery(w, "5b0d29")).toBe(false);
  });
});
