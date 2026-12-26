import raw from "../data/laws.json";
import {
  type Provision,
  type Rule,
  type Warning,
  amendment,
  article,
  provision,
  report,
  rules,
} from "../src/data";
import { isConfirmed, selectLaws } from "./select";

export type Quotation = { Anchor: string; Caption: string; Text: string };
export type LawFacts = {
  LawId: string;
  LawNum: string;
  Promulgated: string;
  Abbrevs: string[];
  Category: string;
  RevisionId: string;
  Enforced: string;
  AmendedBy: string | null;
  Articles: number;
  Divisions: string[];
  Provisions: Record<string, Quotation | undefined>;
  /** Where else in the law the words of a `read-as-quote` warning stand. */
  Elsewhere: Record<string, (Provision & { Anchor: string })[] | undefined>;
};
export type Law = LawFacts & { title: string; confirmed: boolean; warnings: Warning[] };

const facts = new Map((raw as { AsOf: string; Laws: LawFacts[] }).Laws.map((law) => [law.LawId, law]));
export const snapshotDate = raw.AsOf;
const warningsOf = Map.groupBy(report.Warnings, (w) => w.LawId);

// data/laws.json leaves out the selected laws whose warnings their own text explains.
export const laws: Law[] = selectLaws(report.Warnings).flatMap(({ id, title, confirmed }) => {
  const law = facts.get(id);
  if (law === undefined) return [];
  return [{ ...law, title, confirmed, warnings: warningsOf.get(id) ?? [] }];
});
export const confirmedLaws = laws.filter((law) => law.confirmed);
export const otherLaws = laws.filter((law) => !law.confirmed);

export const count = (warnings: Warning[], rule: Rule, confidence?: Warning["Confidence"]) =>
  warnings.filter((w) => w.Rule === rule && (confidence === undefined || w.Confidence === confidence)).length;
export const foundRules = (law: Law) => rules.filter((rule) => count(law.warnings, rule) > 0);

/** The page of the revision that was checked, at a provision when `anchor` is given. */
export const eGov = (law: LawFacts, anchor = "") =>
  `https://laws.e-gov.go.jp/law/${law.LawId}/${law.RevisionId.slice(law.LawId.length + 1)}${anchor && `#${anchor}`}`;

/** Abbreviations for metadata, without those that e-Gov writes with a middle dot. */
export const plainAbbrevs = (law: LawFacts) => law.Abbrevs.filter((name) => !name.includes("\u30fb"));

const [longest, shorter] = [28, 24];
/** What a search result can show of the title. */
export function shortTitle(law: Law): string {
  const names = plainAbbrevs(law);
  // e-Gov lists the name of the former act (薬事法) first.
  const abbrev = names.find((name) => name.startsWith("薬機法")) ?? names[0];
  if (law.title.length <= longest) return law.title;
  return abbrev !== undefined && abbrev.length <= longest ? abbrev : `${law.title.slice(0, shorter)}…`;
}

/** The law number in Arabic numerals, where the law ID holds all of it. */
export const arabicNumber = (law: LawFacts) =>
  /^\d{3}(AC|CO|IO)/.test(law.LawId) ? amendment(law.LawId) : undefined;

/** The law number for metadata, which keeps clear of the middle dot that joint orders have. */
export const plainNumber = (law: LawFacts) =>
  arabicNumber(law) ?? (law.LawNum.includes("\u30fb") ? undefined : law.LawNum);

export const day = (iso: string) => {
  const [year, month, date] = iso.split("-").map(Number);
  return `${year}年${month}月${date}日`;
};

export function finding(w: Warning): string {
  const here = provision(w.Source);
  switch (w.Rule) {
    case "read-as-quote":
      return `${here}の読み替え規定が引用する文言が${w.Targets.map(provision).join("と")}にない`;
    case "read-as-quote-external":
      return `${here}の読み替え規定が引用する文言が${w.TargetLawTitle}${w.Targets.map(provision).join("と")}にない`;
    case "read-as-overlap":
      return `${here}の読み替え規定で 2 つの引用が重なる`;
    case "relative-ref":
      return `${here}の「${w.Quoted}」が指す規定がない`;
    case "missing-unit":
      return `${here}の「${w.Quoted}」に単位の字がない`;
    case "numbering":
      return `${article(w.Source.Article)}で番号が重複しているか飛んでいる`;
    case "toc-range":
      return "目次に書かれた条の範囲と本則の条が合わない";
    case "referenced-term":
      return `${here}の「${w.Quoted}」の語が参照先にない`;
    case "brackets":
      return `${here}で括弧の開きと閉じが対応していない`;
    case "spelling":
      return `${here}の「${w.Quoted}」の表記がほかの箇所と違う`;
    case "unused-definition":
      return `${here}で定義した「${w.Quoted}」がほかで使われていない`;
    case "near-term":
      return `${here}の「${w.Quoted}」が定義語と 1 字違う`;
    case "definition-scope":
      return `${here}の「${w.Quoted}」が定義の範囲の外で使われている`;
  }
}

/** Whether the words stand in the article of the clause, which then probably means that paragraph. */
export const isExplained = (law: Law, w: Warning) =>
  !isConfirmed(w) && (law.Elsewhere[w.Id]?.some((place) => place.Article === w.Source.Article) ?? false);

/** The findings of a law without repeats, the confirmed ones first. */
export const findings = (law: Law) => [
  ...new Set(
    law.warnings
      .toSorted((a, b) => Number(isConfirmed(b)) - Number(isConfirmed(a)))
      .filter((w) => !law.confirmed || isConfirmed(w))
      .filter((w) => w.Confidence !== "low")
      .filter((w) => !isExplained(law, w))
      .map(finding),
  ),
];

/** Pages on the same subject: the act and its orders, then others of the category. */
export function related(law: Law): Law[] {
  const stem = (title: string) => title.replace(/(施行令|施行規則|施行規程)$/, "");
  const others = laws.filter((other) => other !== law);
  const family = others.filter((other) => stem(other.title) === stem(law.title));
  const category = others.filter((other) => other.Category === law.Category && !family.includes(other));
  // Start after this law, so that the links of a large category reach all of it.
  const next = category.filter((other) => laws.indexOf(other) > laws.indexOf(law));
  return [...family, ...next, ...category.filter((other) => !next.includes(other))].slice(0, 6);
}
