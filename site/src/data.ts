import rawOrigins from "../data/origins.json";
import raw from "../data/warnings.json";

export type Provision = { Article: string; Paragraph: number };
export type Confidence = "high" | "medium" | "low";
export type Rule =
  | "read-as-quote"
  | "read-as-quote-external"
  | "read-as-overlap"
  | "relative-ref"
  | "missing-unit"
  | "numbering"
  | "toc-range"
  | "referenced-term"
  | "brackets"
  | "spelling"
  | "unused-definition"
  | "near-term"
  | "definition-scope";

export type Warning = {
  Id: string;
  Rule: Rule;
  Status: string;
  LawId: string;
  LawTitle: string;
  Source: Provision;
  Scope: string;
  Targets: Provision[];
  Quoted: string;
  Nearest: string;
  Confidence: Confidence;
  Context?: string;
  Actual?: string;
  TargetLawId?: string;
  TargetLawTitle?: string;
  Replacement?: string;
};

/** The crate that gave the warnings: its version and the digest of its source. */
type Generator = { Version: string; Source: string };

type Report = {
  Generator: Generator;
  AsOf: string;
  Laws: number;
  LawsWithoutArticles: number;
  Counts: { Clauses: number; Checked: number };
  ExternalChecked: number;
  Readings: {
    Several: number;
    FinerScope: number;
    Independent: number;
    OrderChanges: number;
    DirectionChanges: number;
  };
  Warnings: Warning[];
};

export type Origin = { Id: string; FirstRevisionId: string; Kind: string };

export const report = raw as Report;

export const origins = new Map((rawOrigins as { Origins: Origin[] }).Origins.map((o) => [o.Id, o]));

export const rules: Rule[] = [
  "read-as-quote",
  "read-as-quote-external",
  "read-as-overlap",
  "relative-ref",
  "missing-unit",
  "numbering",
  "toc-range",
  "referenced-term",
  "brackets",
  "spelling",
  "unused-definition",
  "near-term",
  "definition-scope",
];

export const ruleLabel: Record<Rule, string> = {
  "read-as-quote": "読み替えの引用",
  "read-as-quote-external": "読み替えの引用 (別の法令)",
  "read-as-overlap": "読み替えの引用の重なり",
  "relative-ref": "相対参照",
  "missing-unit": "単位の脱字",
  numbering: "番号",
  "toc-range": "目次",
  "referenced-term": "参照先にない語",
  brackets: "括弧の対応",
  spelling: "表記の不統一",
  "unused-definition": "使われない定義",
  "near-term": "定義語と 1 字違い",
  "definition-scope": "定義の範囲の外",
};

export const ruleNote: Record<Rule, string> = {
  "read-as-quote":
    "「第○条中「A」とあるのは「B」と読み替える」の A が、同じ法令の引用先の条や項にありません。引用先だけが改正されると生じます。",
  "read-as-quote-external":
    "別の法令の条を引用する読み替えの A が、その法令の条や項にありません。法令名、法令番号、定義された略称で法令を特定できた句だけを照合します。",
  "read-as-overlap":
    "同じ条や項を読み替える 2 つの句の引用が、条文の上で一部だけ重なっています。どちらの句を先に適用するかで、読み替えたあとの文が変わります。",
  "relative-ref":
    "「前条第二項」「次項」「前三号」のように位置で指す参照の先に、項や号がありません。間に条を追加する改正で指す先がずれると生じます。",
  "missing-unit": "「第九十八第二項」のように、条番号のあとの「条」が抜けている参照です。",
  numbering: "同じ条の中に同じ番号の項、同じ項の中に同じ番号の号が 2 つあるか、号の番号が飛んでいます。",
  "toc-range": "目次が章や節に書く条の範囲「（第 A 条―第 B 条）」の外に、その章や節の条があります。",
  "referenced-term":
    "「前項に規定する X」「第 N 項に規定する X」の X が、指している項の文にありません。X が 5 字以上の語のときだけ検査します。",
  brackets: "1 つの項の中で、鉤括弧か丸括弧の開きと閉じが対応していません。読み替え規定の項は検査しません。",
  spelling:
    "同じ法令の中で、同じ片仮名の語を小書きの字 (ッ、ャ、ァ) と大きい字 (ツ、ヤ、ア) の両方で書いています。ほかの法令の題名を元の表記で引用している場合を含みます。",
  "unused-definition": "「以下「X」という。」で定義した語が、定義の箇所のほかに出てきません。",
  "near-term":
    "定義した語と 1 字だけ違う語が、まれに使われています。別の語であることが多く、誤検出が大半を占めます。",
  "definition-scope":
    "「以下この条において「X」という。」と定義した語が、定義のない別の条で使われています。一般の語であることが多く、誤検出が大半を占めます。",
};

export const confidenceLabel: Record<Confidence, string> = { high: "高", medium: "中", low: "低" };

export const confidenceNote: Record<Confidence, string> = {
  high: "条文を読んで食い違いを確認した警告と、番号、目次、脱字のように条文の構造だけで決まる警告です。",
  medium: "誤検出を含みます。参照先や法令を取り違えた場合や、同じ意味の言い換えの場合があります。",
  low: "誤検出が大半を占めるとみられる警告です。",
};

const statusLabel: Record<string, string> = {
  absent: "引用先に文言がない",
  "other-paragraph": "同じ条の別の項にある",
  "no-paragraph": "引用先の項がない",
  "no-article": "引用先の条がない",
};

export function status(w: Warning): string {
  return statusLabel[w.Status] ?? w.Status;
}

export type LawKind = "法律" | "政令、勅令" | "府省令、規則";

export function lawKind(lawId: string): LawKind {
  const code = /^\d{3}([A-Z]+)/.exec(lawId)?.[1] ?? "";
  if (code === "CONSTITUTION" || code === "AC") {
    return "法律";
  }
  if (code === "CO" || code === "IO") {
    return "政令、勅令";
  }
  return "府省令、規則";
}

export function article(num: string): string {
  if (num === "") {
    return "本則";
  }
  const [head, ...branches] = num.split("_");
  return `第${head ?? ""}条${branches.map((b) => `の${b}`).join("")}`;
}

export function provision(p: Provision): string {
  if (p.Article === "") {
    return p.Paragraph > 0 ? `第${p.Paragraph}項` : "本則";
  }
  return p.Paragraph > 0 ? `${article(p.Article)}第${p.Paragraph}項` : article(p.Article);
}

const eras: Record<string, string> = { "1": "明治", "2": "大正", "3": "昭和", "4": "平成", "5": "令和" };

export function amendment(id: string): string {
  if (id === "321CONSTITUTION") {
    return "日本国憲法";
  }
  const m = /^(\d)(\d{2})([A-Z]+)(\d+)$/.exec(id);
  if (m === null) {
    return id;
  }
  const [, era, year, code, digits] = m;
  const law = code === "AC" || code === "CO" || code === "IO";
  const kind = code === "AC" ? "法律" : code === "CO" ? "政令" : code === "IO" ? "勅令" : "の省令または規則";
  // The digits before the last four of an act tell who submitted the bill: 1000000202 is No. 202.
  const number = Number(digits?.slice(law ? -4 : -3));
  return `${eras[era ?? ""] ?? ""}${Number(year) === 1 ? "元" : Number(year)}年${kind}第${number}号`;
}

const originLabel: Record<string, string> = {
  "target-changed": "この改正で引用先の文言が変わり、読み替えの引用が元のまま残りました。",
  "clause-new": "この読み替えの句は、この版で書かれました。",
  renumbered: "この版で引用先の条や項の番号が変わりました。",
  "was-unchecked": "この版から、機械で照合できる書き方になりました。",
};

export function originText(o: Origin): string {
  const [, date, amend] = o.FirstRevisionId.split("_");
  const day =
    date === undefined
      ? ""
      : `${Number(date.slice(0, 4))}年${Number(date.slice(4, 6))}月${Number(date.slice(6, 8))}日`;
  if (o.Kind === "enacted") {
    return `この警告は制定時 (${day}施行) から出ています。`;
  }
  if (o.Kind === "oldest") {
    return `この警告は e-Gov にある最も古い版 (${day}施行) から出ています。どの改正で生じたかは、版の履歴からは分かりません。`;
  }
  const since = `この警告は${day}施行の版 (${amendment(amend ?? "")}) から出ています。`;
  const label = originLabel[o.Kind];
  return label === undefined ? since : `${since}${label}`;
}
