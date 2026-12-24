import { type Confidence, type LawKind, type Warning, article, lawKind, rules } from "./data";

export const confidences: Confidence[] = ["high", "medium", "low"];
export const kinds: ("すべて" | LawKind)[] = ["すべて", lawKind("000AC"), lawKind("000CO"), lawKind("000M")];
export const defaultShown: Confidence[] = ["high", "medium"];

export type Filters = { query: string; shown: Confidence[]; kind: string; rule: string };

export const defaultFilters: Filters = {
  query: "",
  shown: defaultShown,
  kind: "すべて",
  rule: "すべて",
};

export function actual(text: string): string {
  const items = /^(\S*)\/(\d+): (\d+) items(?:, item (\d+) of them)?$/.exec(text);
  if (items !== null) {
    const [, num, paragraph, count, position] = items;
    const where = `${article(num ?? "")}第${paragraph}項は${count}号まで`;
    return position === undefined ? `${where}です` : `${where}で、この参照は${position}番目の号にあります`;
  }
  const paragraphs = /^(\S*): (\d+) paragraphs$/.exec(text);
  if (paragraphs !== null) {
    return `${article(paragraphs[1] ?? "")}は${paragraphs[2]}項までです`;
  }
  return text;
}

export function bracket(text: string): string {
  const open = /^(.) not closed$/.exec(text);
  if (open !== null) {
    return `「${open[1]}」が閉じていません`;
  }
  const close = /^(.) without (.)$/.exec(text);
  return close === null ? text : `「${close[1]}」に対応する「${close[2]}」がありません`;
}

/** The state of the controls as the query string writes it: `c`, `rule`, `kind` and `q`. */
export function readFilters(search: string = window.location.search): Filters {
  const params = new URLSearchParams(search);
  const c = params.get("c");
  const rule = params.get("rule") ?? "";
  // Links made before the labels changed write U+30FB between the kinds.
  const kind = (params.get("kind") ?? "").replace("\u30fb", "、");
  return {
    query: params.get("q") ?? "",
    shown: c === null ? defaultShown : confidences.filter((x) => c.split(",").includes(x)),
    kind: (kinds as string[]).includes(kind) ? kind : "すべて",
    rule: (rules as string[]).includes(rule) ? rule : "すべて",
  };
}

export function writeFilters(filters: Filters): string {
  const params = new URLSearchParams();
  if (filters.shown.join(",") !== defaultShown.join(",")) {
    params.set("c", filters.shown.join(","));
  }
  if (filters.rule !== "すべて") {
    params.set("rule", filters.rule);
  }
  if (filters.kind !== "すべて") {
    params.set("kind", filters.kind);
  }
  if (filters.query !== "") {
    params.set("q", filters.query);
  }
  const text = params.toString();
  return text === "" ? "" : `?${text}`;
}

export function decodeHashId(hash: string): string {
  const raw = hash.startsWith("#") ? hash.slice(1) : hash;
  if (raw === "") {
    return "";
  }
  try {
    return decodeURIComponent(raw);
  } catch {
    return "";
  }
}

export function withHashConfidence(
  filters: Filters,
  hash: string,
  warnings: readonly Pick<Warning, "Id" | "Confidence">[],
): Filters {
  const id = decodeHashId(hash);
  if (id === "") {
    return filters;
  }
  const target = warnings.find((w) => w.Id === id);
  if (target === undefined || filters.shown.includes(target.Confidence)) {
    return filters;
  }
  return {
    ...filters,
    shown: confidences.filter((c) => filters.shown.includes(c) || c === target.Confidence),
  };
}

export function matchesQuery(
  w: Pick<Warning, "Id" | "LawId" | "LawTitle" | "TargetLawTitle" | "Quoted">,
  trimmedQuery: string,
): boolean {
  if (trimmedQuery === "") {
    return true;
  }
  return (
    w.LawTitle.includes(trimmedQuery) ||
    (w.TargetLawTitle?.includes(trimmedQuery) ?? false) ||
    w.LawId.includes(trimmedQuery) ||
    w.Quoted.includes(trimmedQuery) ||
    w.Id.startsWith(trimmedQuery)
  );
}
