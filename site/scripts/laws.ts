// Write data/laws.json: what the tools site quotes from the laws it has a page for.
// Reads the revisions in force on the date of data/warnings.json from the e-Gov API.
// Usage: node scripts/laws.ts
import { writeFile } from "node:fs/promises";
import report from "../data/warnings.json" with { type: "json" };
import type { Warning } from "../src/data.ts";
import { isConfirmed, selectLaws, shownWarnings } from "../tools/select.ts";

type Element = { tag: string; attr?: Record<string, string>; children?: (Element | string)[] };
type Provision = { Anchor: string; Caption: string; Text: string };
type Place = { Article: string; Paragraph: number; Anchor: string };

const units: Record<string, string> = {
  Part: "Pa",
  Chapter: "Ch",
  Section: "Se",
  Subsection: "Ss",
  Division: "Di",
};
const skipped = new Set(["Rt", "ParagraphNum", "TableStruct", "FigStruct", "StyleStruct", "AppdxTable"]);
const warnings = report.Warnings as Warning[];
const warningsOf = Map.groupBy(warnings, (w) => w.LawId);
/** The characters kept on each side of the words a warning quotes. */
const MARGIN = 160;

const nodes = (element: Element) =>
  (element.children ?? []).filter((child): child is Element => typeof child !== "string");
const child = (element: Element, tag: string) => nodes(element).find((node) => node.tag === tag);
function text(element: Element | undefined): string {
  if (element === undefined || skipped.has(element.tag)) return "";
  const inner = (element.children ?? [])
    .map((node) => (typeof node === "string" ? node.trim() : text(node)))
    .join("");
  if (/^(Item|Subitem\d*)$/.test(element.tag)) return `\n${inner}`;
  return /^(Item|Subitem\d*)Title$/.test(element.tag) && inner !== "" ? `${inner}\u3000` : inner;
}

/** The text without the breaks that `text` puts before items. */
const plain = (element: Element) => text(element).replaceAll(/[\n\u3000]/g, "");

/** Every article of the main provision with the `id` e-Gov gives its element. */
function readArticles(main: Element) {
  const articles = new Map<string, { anchor: string; caption: string; paragraphs: Map<string, Element> }>();
  const paragraphsOf = (element: Element) =>
    new Map(
      nodes(element)
        .filter((node) => node.tag === "Paragraph")
        .map((node) => [node.attr?.["Num"] ?? "", node]),
    );
  const walk = (element: Element, path: string) => {
    for (const node of nodes(element)) {
      const num = node.attr?.["Num"] ?? "";
      const unit = units[node.tag];
      if (unit !== undefined) walk(node, `${path}-${unit}_${num}`);
      else if (node.tag === "Article" && !articles.has(num))
        articles.set(num, {
          anchor: `${path}-At_${num}`,
          caption: text(child(node, "ArticleCaption")),
          paragraphs: paragraphsOf(node),
        });
    }
  };
  walk(main, "Mp");
  if (articles.size === 0) articles.set("", { anchor: "Mp", caption: "", paragraphs: paragraphsOf(main) });
  return articles;
}

function excerpt(full: string, needles: string[]): string {
  const needle = needles.find((part) => part !== "" && full.includes(part)) ?? "";
  const at = needle === "" ? 0 : full.indexOf(needle);
  const start = Math.max(0, at - MARGIN);
  const end = Math.min(full.length, at + needle.length + MARGIN);
  return `${start > 0 ? "(前略)" : ""}${full.slice(start, end)}${end < full.length ? "(後略)" : ""}`;
}

async function readLaw(id: string) {
  const url = `https://laws.e-gov.go.jp/api/2/law_data/${id}?asof=${report.AsOf}&response_format=json`;
  const response = await fetch(url);
  if (!response.ok) throw Error(`${url}: ${response.status}`);
  const { law_info: law, revision_info: revision, law_full_text: full } = await response.json();
  const main = child(child(full, "LawBody") ?? full, "MainProvision");
  if (main === undefined) throw Error(`${id} has no main provision`);
  const articles = readArticles(main);
  const provisions: Record<string, Provision> = {};
  const elsewhere: Record<string, Place[]> = {};
  /** The other paragraphs that have the words a read-as clause quotes, those of its article first. */
  const standing = ({ Source: source, Quoted: quoted }: Warning) => {
    const places: Place[] = [];
    for (const [num, article] of articles)
      for (const [paragraph, element] of article.paragraphs) {
        const here = {
          Article: num,
          Paragraph: Number(paragraph),
          Anchor: `${article.anchor}-Pr_${paragraph}`,
        };
        const same = num === source.Article && here.Paragraph === source.Paragraph;
        // A clause that quotes the words for another reading is not the provision itself.
        if (!same && plain(element).replaceAll(`「${quoted}」`, "").includes(quoted)) places.push(here);
      }
    const near = (place: Place) => Number(place.Article === source.Article);
    return places.sort((a, b) => near(b) - near(a)).slice(0, 3);
  };
  const quote = (num: string, paragraph: number, needles: string[]) => {
    const article = articles.get(num);
    if (article === undefined) return undefined;
    const found = article.paragraphs.get(String(paragraph));
    const whole = found ?? [...article.paragraphs.values()];
    const source = Array.isArray(whole) ? whole.map(text).join("") : text(whole);
    const anchor = found === undefined ? article.anchor : `${article.anchor}-Pr_${paragraph}`;
    return { Anchor: anchor, Caption: article.caption, Text: excerpt(source, needles) };
  };
  for (const warning of shownWarnings(warningsOf.get(id) ?? [])) {
    const { Article: num, Paragraph: paragraph } = warning.Source;
    const source = quote(num, paragraph, [`「${warning.Quoted}」`, warning.Quoted]);
    if (source === undefined) throw Error(`${id} has no article ${num}`);
    // The words can stand in a table, which the excerpt leaves out.
    if (!source.Text.includes(warning.Quoted)) source.Text = "";
    provisions[`${warning.Id}/source`] = source;
    const [first] = warning.Targets;
    if (warning.Rule === "read-as-quote") elsewhere[warning.Id] = standing(warning);
    if (first === undefined || warning.TargetLawId) continue;
    const overlap = warning.Rule === "read-as-overlap";
    const target = quote(first.Article, first.Paragraph, [overlap ? warning.Quoted : warning.Nearest]);
    if (target === undefined) continue;
    const article = articles.get(first.Article);
    const cited = article?.paragraphs.get(String(first.Paragraph));
    if (warning.Status === "absent" && cited && plain(cited).includes(warning.Quoted))
      throw Error(`${id} ${warning.Id}: the revision has the quoted words`);
    provisions[`${warning.Id}/target`] = target;
  }
  const divisions = nodes(main).filter((node) => units[node.tag] !== undefined);
  return {
    LawId: id,
    LawNum: law.law_num,
    Promulgated: law.promulgation_date,
    Abbrevs: (revision.abbrev ?? "").split(",").filter(Boolean),
    Category: revision.category,
    RevisionId: revision.law_revision_id,
    Enforced: revision.amendment_enforcement_date,
    AmendedBy: revision.amendment_law_num,
    Articles: articles.has("") ? 0 : articles.size,
    Divisions: divisions.map((node) => text(child(node, `${node.tag}Title`))),
    Provisions: provisions,
    Elsewhere: elsewhere,
  };
}

const ids = selectLaws(warnings).map((law) => law.id);
const laws: Awaited<ReturnType<typeof readLaw>>[] = [];
const queue = [...ids];
await Promise.all(
  Array.from({ length: 6 }, async () => {
    for (let id = queue.shift(); id !== undefined; id = queue.shift()) laws.push(await readLaw(id));
  }),
);
// A law outside the confirmed ones needs a warning that its own text does not explain: the words
// a clause quotes often stand in the paragraph before it, which it means by 同項.
const explained = (law: (typeof laws)[number], { Id: id, Source: source }: Warning) =>
  law.Elsewhere[id]?.some((place) => place.Article === source.Article) ?? false;
const kept = laws.filter((law) => {
  const own = shownWarnings((warningsOf.get(law.LawId) ?? []).filter((w) => w.Confidence !== "low"));
  return own.some((w) => isConfirmed(w) || !explained(law, w));
});
console.log(
  `left out: ${laws
    .filter((law) => !kept.includes(law))
    .map((law) => law.LawId)
    .join(", ")}`,
);
kept.sort((a, b) => ids.indexOf(a.LawId) - ids.indexOf(b.LawId));
await writeFile(
  new URL("../data/laws.json", import.meta.url),
  `${JSON.stringify({ AsOf: report.AsOf, Laws: kept })}\n`,
);
console.log(`${kept.length} laws`);
