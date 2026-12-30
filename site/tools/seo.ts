import { report } from "../src/data";
import { type Law, confirmedLaws, eGov, findings, laws, plainAbbrevs, plainNumber, shortTitle } from "./laws";

export const ORIGIN = "https://s.conao3.com";
export const BASE = "/tools/ritsulint/";
export const lawPath = (law: Law) => `${BASE}laws/${law.LawId}/`;

export type Page = {
  path: string;
  title: string;
  description: string;
  heading: string;
  image: string;
  law?: Law;
};

export const homePage: Page = {
  path: BASE,
  title: "法令の条文の食い違いを自動検査した結果 | ritsulint",
  description: `e-Gov 法令検索の法令 ${report.Laws.toLocaleString("en")} 件を 13 種類のルールで検査した結果です。読み替え規定の引用や「前条第二項」のような参照が条文と合わない箇所を、法令ごとに条文つきで確認できます。`,
  heading: "法令の条文の食い違いを自動検査した結果",
  image: "index",
};

const LIMIT = 118;

function lawDescription(law: Law): string {
  const number = plainNumber(law);
  const close = law.confirmed
    ? "該当箇所の条文と、いつの版から続いているかを掲載しています。"
    : "誤検出を含む警告を、該当箇所の条文とあわせて掲載しています。";
  const [first = "", ...rest] = findings(law);
  const places = rest.length + 1;
  const more =
    rest.length > 0
      ? `など ${places} か所${law.confirmed ? "を検出しました。" : "に警告が出ました。"}`
      : `${law.confirmed ? "こと" : "可能性"}を検出しました。`;
  const name = `${shortTitle(law)}${number === undefined ? "" : ` (${number}) `}`;
  const lead = `${name}の条文を自動検査し、`;
  const result =
    lead.length + first.length + more.length + close.length <= LIMIT
      ? first + more
      : `条文どうしが食い違う${law.confirmed ? "箇所" : "可能性のある箇所"}を ${places} か所検出しました。`;
  return lead + result + close;
}

export const lawPage = (law: Law): Page => ({
  path: lawPath(law),
  title: `${shortTitle(law)}の条文${law.confirmed ? "の食い違い" : "チェック"}: ${law.confirmed ? "" : "警告 "}${findings(law).length} か所 | ritsulint`,
  description: lawDescription(law),
  heading: `${law.title}の${law.confirmed ? "条文の食い違い" : "条文の自動検査結果"}`,
  image: "laws",
  law,
});

export const pages: Page[] = [homePage, ...laws.map(lawPage)];

const author = {
  "@type": "Person",
  "@id": `${ORIGIN}${BASE}#author`,
  name: "conao3",
  url: "https://s.conao3.com/ja/portfolio/",
  image: "https://s.conao3.com/assets/icon.jpg",
  jobTitle: "Software Engineer",
  sameAs: [
    "https://github.com/conao3",
    "https://x.com/conao_3",
    "https://www.linkedin.com/in/conao3/",
    "https://techbookfest.org/organization/b48gui73eygdZDs02kqB1C",
  ],
};

/** The host's WebSite is the blog, so these pages describe themselves as WebPages of it. */
export function structuredData(page: Page) {
  const url = ORIGIN + page.path;
  const { law } = page;
  const crumbs = [
    { name: "Conao3 Notes", item: `${ORIGIN}/` },
    { name: "公開ツール一覧", item: `${ORIGIN}/sites/` },
    { name: "ritsulint", item: ORIGIN + BASE },
    ...(law === undefined ? [] : [{ name: law.title, item: url }]),
  ];
  return {
    "@context": "https://schema.org",
    "@graph": [
      {
        "@type": "WebPage",
        "@id": `${url}#webpage`,
        url,
        name: page.title,
        description: page.description,
        inLanguage: "ja",
        isPartOf: { "@type": "WebSite", name: "Conao3 Notes", url: `${ORIGIN}/` },
        breadcrumb: { "@id": `${url}#breadcrumb` },
        primaryImageOfPage: `${ORIGIN}${BASE}og/${page.image}.png`,
        author: { "@id": author["@id"] },
        ...(law === undefined
          ? { mainEntity: { "@id": `${url}#app` } }
          : {
              about: {
                "@type": "Legislation",
                name: law.title,
                ...(plainAbbrevs(law).length > 0 && { alternateName: plainAbbrevs(law) }),
                ...(plainNumber(law) && { legislationIdentifier: law.LawNum }),
                legislationDate: law.Promulgated,
                legislationJurisdiction: "JP",
                sameAs: `https://laws.e-gov.go.jp/law/${law.LawId}`,
                url: eGov(law),
              },
            }),
      },
      ...(law === undefined
        ? [
            {
              "@type": "WebApplication",
              "@id": `${url}#app`,
              url,
              name: "ritsulint",
              description: page.description,
              inLanguage: "ja",
              applicationCategory: "ReferenceApplication",
              operatingSystem: "Any",
              isAccessibleForFree: true,
              offers: { "@type": "Offer", price: 0, priceCurrency: "JPY" },
              author: { "@id": author["@id"] },
            },
          ]
        : []),
      {
        "@type": "BreadcrumbList",
        "@id": `${url}#breadcrumb`,
        itemListElement: crumbs.map((crumb, i) => ({ "@type": "ListItem", position: i + 1, ...crumb })),
      },
      author,
    ],
  };
}

const escape = (value: string) =>
  value.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");
const tag = (name: string, attributes: Record<string, string>) =>
  `<${name} ${Object.entries(attributes)
    .map(([key, value]) => `${key}="${escape(value)}"`)
    .join(" ")} />`;

export function renderHead(page: Page): string {
  const url = ORIGIN + page.path;
  const named = (name: string, content: string) => tag("meta", { name, content });
  const property = (key: string, content: string) => tag("meta", { property: key, content });
  return [
    `<title>${escape(page.title)}</title>`,
    named("description", page.description),
    named("author", "conao3"),
    tag("link", { rel: "canonical", href: url }),
    property("og:title", page.title),
    property("og:description", page.description),
    property("og:type", "website"),
    property("og:url", url),
    property("og:image", `${ORIGIN}${BASE}og/${page.image}.png`),
    property("og:image:width", "1200"),
    property("og:image:height", "630"),
    property(
      "og:image:alt",
      page.law === undefined ? "法令の条文を自動検査した結果" : "法令ごとの条文の検査結果",
    ),
    property("og:site_name", "Conao3 Notes"),
    property("og:locale", "ja_JP"),
    named("twitter:card", "summary_large_image"),
    named("twitter:site", "@conao_3"),
    named("twitter:creator", "@conao_3"),
    `<meta name="google-adsense-account" content="ca-pub-6967466971667895" />`,
    `<script async src="https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client=ca-pub-6967466971667895" crossorigin="anonymous"></script>`,
    `<script type="application/ld+json">${JSON.stringify(structuredData(page)).replaceAll("<", "\\u003c")}</script>`,
  ].join("\n    ");
}

export const renderSitemap = () => `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${pages.map((page) => `  <url>\n    <loc>${ORIGIN}${page.path}</loc>\n  </url>`).join("\n")}
</urlset>
`;

export const renderLlms = () => `# ritsulint: 日本の法令の条文の自動検査結果

> e-Gov 法令検索が収録する法令 ${report.Laws.toLocaleString("en")} 件 (基準日 ${report.AsOf}) の本則を 13 種類のルールで検査し、条文どうしが食い違う箇所を法令ごとに条文つきで掲載しています。

読み替え規定の引用が引用先の条文にあるか、「前条第二項」のような参照の指す先があるかを知りたいときに使えます。警告は e-Gov のデータ上の不一致を示すもので、官報に載った法令そのものの誤りとは限りません。確度「中」「低」の警告には誤検出が含まれます。HTTP API はありません。手元の法令 XML はコマンド \`ritsulint\` で検査できます。

- [検査結果の一覧](${ORIGIN}${BASE})
- [ソースコードと使い方](https://github.com/conao3/rust-ritsulint)
- [紹介記事](https://s.conao3.com/blog/2026/2a0865)
- [サイトマップ](${ORIGIN}${BASE}sitemap.xml)

## 条文を読んで食い違いを確認した法令

${confirmedLaws.map((law) => `- [${law.title}](${ORIGIN}${lawPath(law)}): ${findings(law)[0]}`).join("\n")}

## 警告のある主な法令

${laws
  .filter((law) => !law.confirmed)
  .map((law) => `- [${law.title}](${ORIGIN}${lawPath(law)})`)
  .join("\n")}
`;
