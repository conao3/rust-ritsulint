import { Link } from "react-aria-components";

import { report, rules } from "./data";
import { Footer } from "./Footer";
import { WarningList } from "./WarningList";
import { focusRing } from "./WarningBody";

const high = report.Warnings.filter((w) => w.Confidence === "high").length;

export function App() {
  return (
    <div className="flex min-h-screen flex-col">
      <div className="mx-auto w-full max-w-4xl flex-1 px-4 py-10">
        <header>
          <div className="flex items-baseline gap-3">
            <h1 className="text-3xl font-bold tracking-tight">ritsulint</h1>
            <Link
              href="https://s.conao3.com/ja/portfolio/"
              target="_blank"
              rel="noopener"
              className={`hidden text-sm text-stone-500 data-[hovered]:text-stone-800 data-[hovered]:underline sm:inline dark:text-stone-400 dark:data-[hovered]:text-stone-200 ${focusRing}`}
            >
              by conao3
            </Link>
          </div>
          <p className="mt-1 text-stone-600 dark:text-stone-300">日本の法令の linter</p>
          <div className="mt-6 space-y-3 text-base leading-7 text-stone-700 dark:text-stone-300">
            <p>
              法令は、ほかの規定を位置 (第○条第○項)
              と文言の引用で指し、語を「以下「X」という。」と定義して使います。条文は改正のたびに一部だけが書き換えられるので、指す先のない参照、引用先にない引用、番号の重複のような食い違いが残ることがあります。ritsulint
              は{" "}
              <Link
                href="https://laws.e-gov.go.jp/"
                target="_blank"
                rel="noreferrer"
                className={`text-blue-800 underline underline-offset-2 dark:text-blue-300 ${focusRing}`}
              >
                e-Gov 法令検索
              </Link>{" "}
              の法令 XML を機械で読み、{rules.length} 種類の検査
              (読み替えの引用、位置で指す参照、番号、目次、括弧、表記、定義した語)
              で見つけた箇所を警告として出します。
            </p>
            <p>
              対象は、e-Gov 法令検索が収録する憲法、法律、政令、勅令、府省令、規則のうち、{report.AsOf}{" "}
              までに施行された {report.Laws.toLocaleString()}{" "}
              件です。各法令のその日までに施行された最新の版の本則を読みます。告示、条例、条約、廃止された法令は
              e-Gov の収録の外にあります。附則と別表は検査していません。警告は{" "}
              {report.Warnings.length.toLocaleString()} 件で、このうち確度「高」は {high.toLocaleString()}{" "}
              件です。読み替えの引用は、句 {report.Counts.Clauses.toLocaleString()}{" "}
              件のうち同じ法令の条や項に解決できた {report.Counts.Checked.toLocaleString()}{" "}
              件と、別の法令を特定できた {report.ExternalChecked.toLocaleString()}{" "}
              件を照合しています。残りの句は引用先を機械で決められず、照合していません。
            </p>
            <p className="rounded-md border border-stone-300 bg-stone-100 px-3 py-2 dark:border-stone-600 dark:bg-stone-800">
              警告は e-Gov
              のデータ上の不一致です。官報に載った法令そのものの誤りかどうかは、改正法令の原文と照合しないと分かりません。確度「中」「低」の警告は誤検出を含みます。
            </p>
            <p>
              ritsulint は Rust で書いたコマンドラインのツールで、条文の読み方
              (漢数字、読み替え規定の分解、参照の解決) を Lean 4 で書いて Rust
              に変換しています。読み替えの意味は「同じ条や項にかかる句を、左から 1 回で同時に読む」と Lean
              で定義し、句を書かれた順に 1
              つずつ置き換えた文と一致する条件を、すべての句と条文について証明しています。2 つ以上の句がかかる{" "}
              {(report.Readings.Several - report.Readings.FinerScope).toLocaleString()}{" "}
              組のうち、この条件を満たすのは {report.Readings.Independent.toLocaleString()} 組です。1
              つずつ置き換えると文が変わる組は {report.Readings.OrderChanges.toLocaleString()}{" "}
              あり、互いを入れ替える読み替えのように、同時に読むことを前提にした書き方がここに入ります。ソースコード、検査の定義、手元の法令
              XML への実行方法は{" "}
              <Link
                href="https://github.com/conao3/rust-ritsulint"
                target="_blank"
                rel="noreferrer"
                className={`text-blue-800 underline underline-offset-2 dark:text-blue-300 ${focusRing}`}
              >
                github.com/conao3/rust-ritsulint
              </Link>{" "}
              にあります。検査の例と仕組みは{" "}
              <Link
                href="https://s.conao3.com/blog/2026/2a0865"
                target="_blank"
                rel="noreferrer"
                className={`text-blue-800 underline underline-offset-2 dark:text-blue-300 ${focusRing}`}
              >
                ブログの記事
              </Link>{" "}
              に書きました。
            </p>
          </div>
        </header>

        <WarningList />
      </div>
      <Footer />
    </div>
  );
}
