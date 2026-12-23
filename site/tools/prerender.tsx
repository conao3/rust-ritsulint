import { renderToStaticMarkup } from "react-dom/server";

import { HomePage, LawPage } from "./pages";
import { BASE, pages, renderHead, renderLlms, renderSitemap } from "./seo";

/** Every text file of the site, from the HTML that Vite wrote for the home page. */
export function renderFiles(template: string): { file: string; text: string }[] {
  const html = pages.map((page) => {
    const body = renderToStaticMarkup(
      page.law === undefined ? <HomePage page={page} /> : <LawPage page={page} law={page.law} />,
    );
    const text = template
      .replace("<!--seo-head-->", () => renderHead(page))
      .replace("<!--page-->", () => body)
      .replace(page.law === undefined ? "" : /\s*<script type="module".*?<\/script>/, "")
      .replace(page.law === undefined ? "" : /\s*<link rel="modulepreload"[^>]*>/g, "");
    return { file: `${page.path.slice(BASE.length)}index.html`, text };
  });
  return [...html, { file: "sitemap.xml", text: renderSitemap() }, { file: "llms.txt", text: renderLlms() }];
}
