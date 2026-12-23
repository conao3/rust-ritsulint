import type { Warning } from "../src/data";

type Listed = Pick<Warning, "Id" | "Rule" | "LawId" | "LawTitle" | "Confidence">;

/** Laws that people look up often. One without a warning of high or medium confidence gets no page. */
const major = new Set([
  "民法",
  "会社法",
  "刑事訴訟法",
  "民事執行法",
  "民事再生法",
  "破産法",
  "会社更生法",
  "家事事件手続法",
  "個人情報の保護に関する法律",
  "著作権法",
  "地方自治法",
  "国家公務員法",
  "地方公務員法",
  "公職選挙法",
  "公職選挙法施行令",
  "社会福祉法",
  "生活保護法",
  "児童福祉法",
  "介護保険法",
  "厚生年金保険法施行規則",
  "健康保険法施行令",
  "健康保険法施行規則",
  "雇用保険法",
  "雇用保険法施行規則",
  "労働安全衛生法施行令",
  "労働安全衛生規則",
  "クレーン等安全規則",
  "特定化学物質障害予防規則",
  "電離放射線障害防止規則",
  "所得税法",
  "所得税法施行規則",
  "法人税法",
  "法人税法施行令",
  "法人税法施行規則",
  "消費税法",
  "消費税法施行令",
  "相続税法",
  "租税特別措置法",
  "租税特別措置法施行令",
  "地方税法",
  "金融商品取引法",
  "銀行法",
  "保険業法",
  "割賦販売法",
  "宅地建物取引業法",
  "建物の区分所有等に関する法律",
  "農地法",
  "土地改良法",
  "建築士法",
  "建築基準法施行令",
  "不動産登記規則",
  "道路運送車両法",
  "道路交通法施行規則",
  "貨物自動車運送事業法",
  "自動車損害賠償保障法",
  "航空法施行規則",
  "船舶安全法施行規則",
  "電気通信事業法",
  "電気通信事業法施行規則",
  "電気事業法施行規則",
  "放送法",
  "無線設備規則",
  "無線局免許手続規則",
  "消防法施行令",
  "消防法施行規則",
  "危険物の規制に関する政令",
  "危険物の規制に関する規則",
  "高圧ガス保安法",
  "一般高圧ガス保安規則",
  "毒物及び劇物取締法施行令",
  "医薬品、医療機器等の品質、有効性及び安全性の確保等に関する法律施行規則",
  "食品衛生法施行規則",
  "学校教育法施行規則",
  "災害対策基本法",
  "環境影響評価法",
  "計量法",
  "旅券法",
  "更生保護法",
]);

/** The two rules whose high-confidence warnings were all read against the provisions. */
const confirmedRules = new Set<string>(["read-as-quote", "relative-ref"]);
const order = { high: 0, medium: 1, low: 2 };
const SHOWN = 12;

export const isConfirmed = (w: Pick<Warning, "Rule" | "Confidence">) =>
  w.Confidence === "high" && confirmedRules.has(w.Rule);

/** The laws that have a page: those with a confirmed mismatch first, then the major ones. */
export function selectLaws(warnings: readonly Pick<Warning, "Rule" | "LawId" | "LawTitle" | "Confidence">[]) {
  const laws = new Map<string, { id: string; title: string; confirmed: boolean }>();
  for (const w of warnings) {
    const confirmed = isConfirmed(w);
    const known = laws.get(w.LawId);
    if (known !== undefined) known.confirmed ||= confirmed;
    else if (confirmed || (major.has(w.LawTitle) && w.Confidence !== "low"))
      laws.set(w.LawId, { id: w.LawId, title: w.LawTitle, confirmed });
  }
  return [...laws.values()].sort(
    (a, b) => Number(b.confirmed) - Number(a.confirmed) || (a.id < b.id ? -1 : 1),
  );
}

/** The warnings a law's page quotes in full, the most certain ones first. */
export function shownWarnings<T extends Listed>(warnings: readonly T[]): T[] {
  return warnings
    .toSorted(
      (a, b) => order[a.Confidence] - order[b.Confidence] || Number(isConfirmed(b)) - Number(isConfirmed(a)),
    )
    .slice(0, SHOWN);
}
