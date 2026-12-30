import type { ReactNode } from "react";

import {
  type Confidence,
  type Provision,
  type Warning,
  article,
  confidenceLabel,
  confidenceNote,
  originText,
  origins,
  provision,
  report,
  ruleLabel,
  ruleNote,
  rules,
} from "../src/data";
import { Footer } from "../src/Footer";
import { WarningBody } from "../src/WarningBody";
import icon from "./icon.jpg";
import {
  type Law,
  type Quotation,
  arabicNumber,
  confirmedLaws,
  count,
  day,
  eGov,
  findings,
  foundRules,
  isExplained,
  laws,
  otherLaws,
  related,
  snapshotDate,
} from "./laws";
import { isConfirmed, shownWarnings } from "./select";
import { BASE, type Page, lawPath } from "./seo";

const levels: Confidence[] = ["high", "medium", "low"];
const link =
  "text-blue-800 underline decoration-blue-800/40 underline-offset-2 hover:decoration-blue-800 dark:text-blue-300 dark:decoration-blue-300/40 dark:hover:decoration-blue-300";
const h2 = "mt-12 text-2xl font-bold tracking-tight";
const p = "mt-3 text-base leading-7";
const muted = "text-stone-600 dark:text-stone-400";
const cell = "px-3 py-2 align-top";
const card = "rounded-lg border border-stone-200 bg-white dark:border-stone-700 dark:bg-stone-800";
const listUrl = (query: Record<string, string>) => `${BASE}?${new URLSearchParams(query)}`;

/** Law text is shown as e-Gov has it, so it can hold characters that the site's own text avoids. */
const LawText = ({ children }: { children: ReactNode }) => <span data-law-text="">{children}</span>;

function Shell({ page, children }: { page: Page; children: ReactNode }) {
  return (
    <div className="flex min-h-screen flex-col">
      <header className="border-b border-stone-200 bg-white dark:border-stone-800 dark:bg-stone-950">
        <div className="mx-auto flex h-14 max-w-4xl items-center gap-3 px-4">
          <a href={BASE} className="flex items-center gap-2 font-semibold">
            <img src={`${BASE}favicon.svg`} alt="" width={28} height={28} />
            ritsulint
          </a>
          <a
            href="https://s.conao3.com/ja/portfolio/"
            className={`hidden text-sm hover:underline sm:inline ${muted}`}
          >
            by conao3
          </a>
          <nav aria-label="サイト内" className="ml-auto flex gap-4 text-sm">
            <a
              href={BASE}
              aria-current={page.law === undefined ? "page" : undefined}
              className="hover:underline aria-[current=page]:font-semibold"
            >
              法令一覧
            </a>
            <a href="https://github.com/conao3/rust-ritsulint" className="hover:underline">
              GitHub
            </a>
          </nav>
        </div>
      </header>
      <main className="mx-auto w-full max-w-4xl flex-1 px-4 pt-6 pb-14">{children}</main>
      <aside aria-label="広告" className="mx-auto w-full max-w-4xl px-4 pb-12">
        <div className="min-h-[250px] overflow-hidden rounded-lg border border-stone-200 bg-white px-4 py-3 dark:border-stone-700 dark:bg-stone-800">
          <span className={`block text-xs ${muted}`}>広告</span>
          <ins
            className="adsbygoogle"
            style={{ display: "block" }}
            data-ad-client="ca-pub-6967466971667895"
            data-ad-slot="7693682673"
            data-ad-format="auto"
            data-full-width-responsive="true"
          />
          <script
            dangerouslySetInnerHTML={{
              __html: "(window.adsbygoogle = window.adsbygoogle || []).push({});",
            }}
          />
        </div>
      </aside>
      <Footer icon={icon} />
    </div>
  );
}

const Caution = () => (
  <p className="mt-4 rounded-md border border-stone-300 bg-stone-100 px-3 py-2 text-base leading-7 dark:border-stone-600 dark:bg-stone-800">
    警告は e-Gov
    のデータ上の不一致です。官報に載った法令そのものの誤りかどうかは、改正法令の原文と照合しないと分かりません。確度「中」「低」の警告は誤検出を含みます。
  </p>
);

function Quote({ law, label, quotation }: { law: Law; label: string; quotation?: Quotation }) {
  if (quotation === undefined || quotation.Text === "") return null;
  return (
    <blockquote className="mt-3 border-l-4 border-stone-300 pl-3 dark:border-stone-600">
      <p className={`text-sm ${muted}`}>
        <a href={eGov(law, quotation.Anchor)} className={link}>
          {label}
        </a>
        {quotation.Caption !== "" && <LawText> {quotation.Caption}</LawText>}
      </p>
      <p className="mt-1 font-serif text-[0.9375rem] leading-7 break-all whitespace-pre-line">
        <LawText>{quotation.Text}</LawText>
      </p>
    </blockquote>
  );
}

/** A target whose paragraph does not exist is shown with its article. */
const targetLabel = (warning: Warning, target: Provision, quotation?: Quotation) =>
  `${warning.Rule === "relative-ref" ? "参照先" : "引用先"}の${quotation?.Anchor.includes("-Pr_") ? provision(target) : article(target.Article)}の条文`;

function Finding({ law, warning }: { law: Law; warning: Warning }) {
  const source = law.Provisions[`${warning.Id}/source`];
  const target = law.Provisions[`${warning.Id}/target`];
  const origin = origins.get(warning.Id);
  const elsewhere = law.Elsewhere[warning.Id] ?? [];
  const [first] = warning.Targets;
  const where = warning.Rule === "toc-range" ? "目次" : provision(warning.Source);
  return (
    <li id={warning.Id} className={`scroll-mt-4 p-4 ${card}`}>
      <h3 className="flex flex-wrap items-center gap-x-3 gap-y-1 text-lg font-semibold">
        {source === undefined || warning.Rule === "toc-range" ? (
          where
        ) : (
          <a href={eGov(law, source.Anchor)} className={link}>
            {where}
          </a>
        )}
        <span className="rounded border border-stone-300 px-1.5 py-0.5 text-sm font-normal dark:border-stone-600">
          {ruleLabel[warning.Rule]}
        </span>
        <span className="text-sm font-normal">
          {isConfirmed(warning) ? "条文を読んで確認済み" : `確度 ${confidenceLabel[warning.Confidence]}`}
        </span>
      </h3>
      <div data-law-text="">
        <WarningBody warning={warning} />
      </div>
      {warning.Rule !== "toc-range" && <Quote law={law} label={`${where}の条文`} quotation={source} />}
      {first !== undefined && (
        <Quote law={law} label={targetLabel(warning, first, target)} quotation={target} />
      )}
      {elsewhere.length > 0 && !isConfirmed(warning) && (
        <p className="mt-3 text-base leading-7">
          引用された文言は、同じ法令の
          {elsewhere.map((place, i) => (
            <span key={place.Anchor}>
              {i > 0 && "と"}
              <a href={eGov(law, place.Anchor)} className={link}>
                {provision(place)}
              </a>
            </span>
          ))}
          にあります。
          {isExplained(law, warning) && "読み替えの対象がこの規定なら、警告は誤検出です。"}
        </p>
      )}
      {origin !== undefined && <p className={`mt-3 text-sm leading-6 ${muted}`}>{originText(origin)}</p>}
    </li>
  );
}

function Facts({ law }: { law: Law }) {
  const number = arabicNumber(law);
  const rows: [string, ReactNode][] = [
    ["法令番号", <LawText key="number">{number ? `${law.LawNum} (${number})` : law.LawNum}</LawText>],
    ["略称", law.Abbrevs.length > 0 ? <LawText key="abbrevs">{law.Abbrevs.join("、")}</LawText> : undefined],
    ["分野", law.Category.replaceAll("\u30fb", "、")],
    ["公布日", day(law.Promulgated)],
    [
      "検査した版",
      <a key="revision" href={eGov(law)} className={link}>
        {day(law.Enforced)}施行{law.AmendedBy !== null && <LawText> ({law.AmendedBy}による改正)</LawText>}
      </a>,
    ],
    ["本則の構成", law.Articles > 0 ? `${law.Articles} 条` : "条に分かれていません"],
    [
      "章立て",
      law.Divisions.length > 0 ? (
        <LawText key="divisions">{law.Divisions.map((d) => d.replace("\u3000", " ")).join("、")}</LawText>
      ) : undefined,
    ],
  ];
  return (
    <dl className={`mt-6 grid gap-x-4 gap-y-2 p-4 text-base sm:grid-cols-[7rem_1fr] ${card}`}>
      {rows.map(
        ([name, value]) =>
          value !== undefined && (
            <div key={name} className="contents">
              <dt className={`text-sm leading-7 ${muted}`}>{name}</dt>
              <dd className="leading-7">{value}</dd>
            </div>
          ),
      )}
    </dl>
  );
}

export function LawPage({ page, law }: { page: Page; law: Law }) {
  const shown = shownWarnings(law.warnings).toSorted(
    (a, b) => Number(isExplained(law, a)) - Number(isExplained(law, b)),
  );
  const found = foundRules(law);
  const clean = rules.filter((rule) => !found.includes(rule));
  const all = findings(law);
  const others = related(law);
  const high = law.warnings.filter((w) => w.Confidence === "high").length;
  return (
    <Shell page={page}>
      <nav aria-label="パンくずリスト" className={`text-sm ${muted}`}>
        <a href={BASE} className="hover:underline">
          法令の検査結果
        </a>
        <span aria-hidden="true"> / </span>
        <LawText>{law.title}</LawText>
      </nav>
      <h1 className="mt-4 text-3xl leading-tight font-bold tracking-tight text-balance">
        <span data-law-text="">{page.heading}</span>
      </h1>
      <p className="mt-4 text-lg leading-8">
        {day(snapshotDate)}時点で施行されている本則を 13 種類のルールで検査した結果、
        <strong>{law.warnings.length} 件</strong>の警告が出ました。
        {law.confirmed
          ? `${law.warnings.every(isConfirmed) ? "" : "このうち"}次の箇所は、条文を読んで食い違いを確認しています。`
          : high > 0
            ? `このうち ${high} 件は番号や目次など条文の構造だけで決まる食い違いで、残りは誤検出を含みます。`
            : "いずれも機械による判定で、誤検出を含みます。主な内容は次のとおりです。"}
      </p>
      <ul className="mt-3 list-disc space-y-1 pl-6 text-base leading-7">
        {all.slice(0, 6).map((text) => (
          <li key={text}>
            <LawText>{text}</LawText>
          </li>
        ))}
        {all.length > 6 && <li>ほか {all.length - 6} か所</li>}
      </ul>
      <Facts law={law} />
      <Caution />

      <h2 className={h2}>検出した箇所と条文</h2>
      <ol className="mt-4 space-y-4">
        {shown.map((warning) => (
          <Finding key={warning.Id} law={law} warning={warning} />
        ))}
      </ol>
      {shown.length < law.warnings.length && (
        <p className={p}>
          確度の高いものから {shown.length} 件を掲載しています。
          <a href={listUrl({ c: levels.join(","), q: law.LawId })} className={link}>
            この法令の警告 {law.warnings.length} 件をすべて見る
          </a>
        </p>
      )}

      <h2 className={h2}>ルール別の検査結果</h2>
      <div className={`mt-4 overflow-x-auto ${card}`}>
        <table className="w-full min-w-[36rem] text-left text-[0.9375rem] leading-6">
          <thead className={`border-b border-stone-200 text-sm dark:border-stone-700 ${muted}`}>
            <tr>
              <th className={cell}>ルール</th>
              <th className={cell}>検出する内容</th>
              {levels.map((level) => (
                <th key={level} className={`${cell} text-right whitespace-nowrap`}>
                  確度 {confidenceLabel[level]}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {found.map((rule) => (
              <tr key={rule} className="border-b border-stone-200 last:border-0 dark:border-stone-700">
                <th className={`${cell} font-semibold`}>{ruleLabel[rule]}</th>
                <td className={cell}>{ruleNote[rule]}</td>
                {levels.map((level) => (
                  <td key={level} className={`${cell} text-right tabular-nums`}>
                    {count(law.warnings, rule, level)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className={p}>
        {clean.map((rule) => `「${ruleLabel[rule]}」`).join("")}
        の警告はありません。附則、別表、引用先を機械で決められない読み替え規定は検査の対象外なので、警告がなくても食い違いがないとは限りません。
      </p>

      {others.length > 0 && (
        <>
          <h2 className={h2}>関連する法令の検査結果</h2>
          <ul className="mt-4 list-disc space-y-1 pl-6 text-base leading-7">
            {others.map((other) => (
              <li key={other.LawId}>
                <a href={lawPath(other)} className={link}>
                  <LawText>{other.title}</LawText>
                </a>
              </li>
            ))}
          </ul>
        </>
      )}

      <h2 className={h2}>出典と検査方法</h2>
      <p className={p}>
        条文は{" "}
        <a href={eGov(law)} className={link}>
          e-Gov 法令検索の<LawText>{law.title}</LawText>
        </a>{" "}
        ({day(law.Enforced)}施行の版)
        から引用しています。長い条文は、警告に関係する部分の前後を省略しています。
        <a href={`https://laws.e-gov.go.jp/law/${law.LawId}`} className={link}>
          現行の条文
        </a>
        は、その後の改正で変わっている場合があります。
      </p>
      <p className={p}>
        検査には条文の読み取りを Lean 4 で書いたオープンソースの linter「ritsulint」を使いました。仕組みは
        <a href="https://s.conao3.com/blog/2026/2a0865" className={link}>
          ritsulint の解説記事
        </a>
        で説明しています。
      </p>
    </Shell>
  );
}

function LawList({ items }: { items: Law[] }) {
  return (
    <ul className="mt-4 grid gap-x-8 gap-y-3 md:grid-cols-2">
      {items.map((law) => (
        <li key={law.LawId} className="leading-7">
          <a href={lawPath(law)} className={`font-semibold ${link}`}>
            <LawText>{law.title}</LawText>
          </a>
          <p className={`text-sm leading-6 ${muted}`}>
            <LawText>{findings(law)[0]}</LawText>
          </p>
        </li>
      ))}
    </ul>
  );
}

export function HomePage({ page }: { page: Page }) {
  const { Warnings: warnings } = report;
  return (
    <Shell page={page}>
      <h1 className="mt-2 text-3xl leading-tight font-bold tracking-tight text-balance md:text-4xl">
        {page.heading}
      </h1>
      <p className="mt-4 text-lg leading-8">
        e-Gov 法令検索が収録する法令 {report.Laws.toLocaleString("en")} 件の本則を 13
        種類のルールで検査し、条文どうしが食い違う箇所を一覧にしています。{laws.length}{" "}
        法令には、該当する条文を引用した個別ページがあります。
      </p>
      <p className={p}>
        法令は「第○条第○項」や「前条第二項」のような位置と、文言の引用でほかの規定を指します。改正で引用先だけが変わると、指す先のない参照や、引用先に存在しない引用が残ることがあります。
      </p>
      <Caution />

      <h2 className={h2}>条文を読んで食い違いを確認した法令</h2>
      <p className={p}>
        読み替え規定の引用か、「前条」「次項」のような参照が条文と合わないことを確かめた{" "}
        {confirmedLaws.length} 法令です。
      </p>
      <LawList items={confirmedLaws} />

      <h2 className={h2}>警告のある主な法令</h2>
      <p className={p}>
        参照される機会の多い法令のうち、確度「高」か「中」の警告が出た {otherLaws.length}{" "}
        法令です。誤検出を含みます。
      </p>
      <LawList items={otherLaws} />

      <h2 className={h2}>13 種類の検査</h2>
      <div className={`mt-4 overflow-x-auto ${card}`}>
        <table className="w-full min-w-[36rem] text-left text-[0.9375rem] leading-6">
          <thead className={`border-b border-stone-200 text-sm dark:border-stone-700 ${muted}`}>
            <tr>
              <th className={cell}>ルール</th>
              <th className={cell}>検出する内容</th>
              <th className={`${cell} text-right`}>警告</th>
            </tr>
          </thead>
          <tbody>
            {rules.map((rule) => (
              <tr key={rule} className="border-b border-stone-200 last:border-0 dark:border-stone-700">
                <th className={`${cell} font-semibold`}>{ruleLabel[rule]}</th>
                <td className={cell}>{ruleNote[rule]}</td>
                <td className={`${cell} text-right tabular-nums`}>{count(warnings, rule)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <ul className="mt-4 space-y-1 text-base leading-7">
        {levels.map((level) => (
          <li key={level}>
            確度「{confidenceLabel[level]}」: {confidenceNote[level]}
          </li>
        ))}
      </ul>
      <p className={p}>
        対象は {day(snapshotDate)}
        までに施行された憲法、法律、政令、勅令、府省令、規則です。告示、条例、条約と、附則、別表は含みません。検査の仕組みは
        <a href="https://s.conao3.com/blog/2026/2a0865" className={link}>
          ritsulint の解説記事
        </a>
        、手元の法令 XML を検査する方法は
        <a href="https://github.com/conao3/rust-ritsulint" className={link}>
          GitHub のリポジトリ
        </a>
        にあります。
      </p>

      <h2 className={h2}>警告を絞り込む</h2>
      <p className={p}>
        個別ページのない法令も含めた {warnings.length.toLocaleString("en")}{" "}
        件の警告を、確度、ルール、法令名で絞り込めます。
      </p>
      <div id="warnings">
        <noscript>絞り込みには JavaScript が必要です。</noscript>
      </div>
    </Shell>
  );
}
