import { useMemo } from "react";
import { Link } from "react-aria-components";

import { type Warning, article, provision, status } from "./data";
import { type Piece, compare } from "./diff";
import { actual, bracket } from "./format";

export const focusRing = "outline-none data-[focus-visible]:ring-2 data-[focus-visible]:ring-blue-600";

function Pieces({ pieces }: { pieces: Piece[] }) {
  return (
    <>
      {pieces.map((p, i) =>
        p.kind === "differs" ? (
          <mark key={i} className="rounded-xs bg-yellow-200 text-inherit dark:bg-yellow-700/60">
            {p.text}
          </mark>
        ) : (
          <span key={i} className={p.kind === "outside" ? "text-stone-400 dark:text-stone-500" : undefined}>
            {p.text}
          </span>
        ),
      )}
    </>
  );
}

const lead = "mt-2 text-base leading-7 text-stone-700 dark:text-stone-300";
const term = "text-sm leading-7 text-stone-500 dark:text-stone-400";
const quote = "font-serif leading-7 break-all";

/** `text` with `part` marked. `only` marks one character of `part`: its first or its last. */
function Emphasized({ text, part, only }: { text: string; part: string; only?: "first" | "last" }) {
  const found = text.indexOf(part);
  if (found === -1 || part === "") {
    return <>{text}</>;
  }
  const at = only === "last" ? found + part.length - 1 : found;
  const length = only === undefined ? part.length : 1;
  return (
    <>
      {text.slice(0, at)}
      <mark className="rounded-xs bg-yellow-200 text-inherit dark:bg-yellow-700/60">
        {text.slice(at, at + length)}
      </mark>
      {text.slice(at + length)}
    </>
  );
}

function ReadAs({ warning }: { warning: Warning }) {
  const diff = useMemo(() => compare(warning.Quoted, warning.Nearest), [warning]);
  const targets = warning.Targets.map(provision).join("、");
  const target =
    warning.TargetLawTitle === undefined ? (
      targets
    ) : warning.TargetLawId !== undefined && warning.TargetLawId !== "" ? (
      <>
        <Link
          href={`https://laws.e-gov.go.jp/law/${warning.TargetLawId}`}
          target="_blank"
          rel="noreferrer"
          className={`text-blue-800 underline decoration-blue-800/30 underline-offset-2 data-[hovered]:decoration-blue-800 dark:text-blue-300 ${focusRing}`}
        >
          {warning.TargetLawTitle}
        </Link>{" "}
        {targets}
      </>
    ) : (
      `${warning.TargetLawTitle} ${targets}`
    );
  return (
    <>
      <p className={lead}>
        <span className="font-medium">{provision(warning.Source)}</span> の読み替えが、
        <span className="font-medium">{target}</span> の文言として次を引用しています。
        <span className="ml-1 text-stone-500 dark:text-stone-400">({status(warning)})</span>
      </p>
      <dl className="mt-3 grid gap-x-3 gap-y-2 text-base sm:grid-cols-[7rem_1fr]">
        <dt className={term}>読み替えの引用</dt>
        <dd className={quote}>
          「<Pieces pieces={diff.quoted} />」
        </dd>
        {warning.Nearest.length > 0 && (
          <>
            <dt className={term}>引用先の近い文</dt>
            <dd className={quote}>
              <Pieces pieces={diff.nearest} />
            </dd>
          </>
        )}
      </dl>
    </>
  );
}

function Reference({ warning }: { warning: Warning }) {
  const unit = warning.Rule === "missing-unit";
  return (
    <>
      <p className={lead}>
        <span className="font-medium">{provision(warning.Source)}</span> の「{warning.Quoted}」
        {unit ? "は、条番号のあとに単位の字がありません。" : "が指す先がありません。"}
      </p>
      <dl className="mt-3 grid gap-x-3 gap-y-2 text-base sm:grid-cols-[7rem_1fr]">
        <dt className={term}>条文</dt>
        <dd className={quote}>
          …<Emphasized text={warning.Context ?? ""} part={warning.Quoted} />…
        </dd>
        {!unit && (
          <>
            <dt className={term}>実際の構造</dt>
            <dd className="leading-6">{actual(warning.Actual ?? "")}</dd>
          </>
        )}
      </dl>
    </>
  );
}

function Overlap({ warning }: { warning: Warning }) {
  return (
    <>
      <p className={lead}>
        <span className="font-medium">{provision(warning.Source)}</span> が{" "}
        <span className="font-medium">{warning.Targets.map(provision).join("と")}</span> を読み替える句のうち
        2 つの引用が、条文の「{warning.Quoted}
        」で一部だけ重なります。左から読むか右から読むかで、読み替えたあとの文が変わります。
      </p>
      <dl className="mt-3 grid gap-x-3 gap-y-2 text-base sm:grid-cols-[7rem_1fr]">
        <dt className={term}>重なる句</dt>
        <dd className={quote}>{warning.Replacement ?? ""}</dd>
        <dt className={term}>左から読んだ文</dt>
        <dd className={quote}>…{warning.Context ?? ""}…</dd>
        <dt className={term}>右から読んだ文</dt>
        <dd className={quote}>…{warning.Actual ?? ""}…</dd>
      </dl>
    </>
  );
}

function Numbering({ warning }: { warning: Warning }) {
  const where =
    warning.Status === "duplicate-paragraph" ? article(warning.Source.Article) : provision(warning.Source);
  const what =
    warning.Status === "duplicate-paragraph"
      ? `第${warning.Quoted}項が 2 つあります。`
      : warning.Status === "duplicate-item"
        ? `第${warning.Quoted.replaceAll("_", "の")}号が 2 つあります。`
        : `号の番号が第${(warning.Actual ?? "").replace("after item ", "")}号の次に第${warning.Quoted}号へ飛んでいます。`;
  return (
    <>
      <p className={lead}>
        <span className="font-medium">{where}</span> に{what}
      </p>
      <dl className="mt-3 grid gap-x-3 gap-y-2 text-base sm:grid-cols-[7rem_1fr]">
        <dt className={term}>2 つ目の文</dt>
        <dd className={quote}>{warning.Context}…</dd>
      </dl>
    </>
  );
}

function Toc({ warning }: { warning: Warning }) {
  const [first, last] = (warning.Actual ?? "").split("..");
  return (
    <>
      <p className={lead}>
        {warning.Status === "toc-malformed"
          ? "目次に書かれた条の範囲に、「第」のない条番号があります。"
          : "目次に書かれた条の範囲の外に、この章や節の条があります。"}
      </p>
      <dl className="mt-3 grid gap-x-3 gap-y-2 text-base sm:grid-cols-[7rem_1fr]">
        <dt className={term}>目次</dt>
        <dd className={quote}>
          {warning.Context}
          {warning.Quoted}
        </dd>
        <dt className={term}>本則の条</dt>
        <dd className="leading-6">
          {article(first ?? "")} から {article(last ?? "")} まで
        </dd>
      </dl>
    </>
  );
}

function Words({ warning }: { warning: Warning }) {
  const here = <span className="font-medium">{provision(warning.Source)}</span>;
  const actual = warning.Actual ?? "";
  const sentence = (() => {
    switch (warning.Rule) {
      case "referenced-term":
        return (
          <>
            {here} の「{warning.Quoted}」が指す第{actual}項に、この語がありません。
          </>
        );
      case "brackets":
        return (
          <>
            {here} で、{bracket(actual)}。
          </>
        );
      case "spelling":
        return (
          <>
            {here} の「{warning.Quoted}」は、同じ法令のほかの箇所と表記が違います。
          </>
        );
      case "unused-definition":
        return (
          <>
            {here} が定義する「{warning.Quoted}」が、定義の箇所のほかに出てきません。
          </>
        );
      case "near-term":
        return (
          <>
            {here} の「{warning.Quoted}」は、定義された語「{actual}」と 1 字違います。
          </>
        );
      default:
        return (
          <>
            {article(actual)} で「この条において」と定義された「{warning.Quoted}」が、{here}{" "}
            で使われています。
          </>
        );
    }
  })();
  const spelling = warning.Rule === "spelling";
  return (
    <>
      <p className={lead}>{sentence}</p>
      <dl className="mt-3 grid gap-x-3 gap-y-2 text-base sm:grid-cols-[7rem_1fr]">
        {(warning.Context ?? "") !== "" && (
          <>
            <dt className={term}>条文</dt>
            <dd className={quote}>
              …
              <Emphasized
                text={warning.Context ?? ""}
                part={warning.Rule === "unused-definition" ? `「${warning.Quoted}」` : warning.Quoted}
                only={
                  warning.Rule !== "brackets" ? undefined : actual.endsWith("not closed") ? "first" : "last"
                }
              />
              …
            </dd>
          </>
        )}
        {warning.Rule === "referenced-term" && warning.Nearest !== "" && (
          <>
            <dt className={term}>指している項</dt>
            <dd className={quote}>{warning.Nearest}…</dd>
          </>
        )}
        {warning.Rule === "definition-scope" && warning.Nearest !== "" && (
          <>
            <dt className={term}>定義</dt>
            <dd className={quote}>
              …<Emphasized text={warning.Nearest} part={`「${warning.Quoted}」`} />…
            </dd>
          </>
        )}
        {spelling && (
          <>
            <dt className={term}>出現</dt>
            <dd className="leading-6">{actual.replaceAll(" times", " 回")}</dd>
          </>
        )}
      </dl>
    </>
  );
}

export function WarningBody({ warning }: { warning: Warning }) {
  switch (warning.Rule) {
    case "read-as-quote":
    case "read-as-quote-external":
      return <ReadAs warning={warning} />;
    case "read-as-overlap":
      return <Overlap warning={warning} />;
    case "relative-ref":
    case "missing-unit":
      return <Reference warning={warning} />;
    case "numbering":
      return <Numbering warning={warning} />;
    case "toc-range":
      return <Toc warning={warning} />;
    default:
      return <Words warning={warning} />;
  }
}
