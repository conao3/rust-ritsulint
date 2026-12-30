import type { ReactNode } from "react";
import { Link } from "react-aria-components";

import { report } from "./data";

const focusRing = "outline-none data-[focus-visible]:ring-2 data-[focus-visible]:ring-blue-600";

function Icon({ children, size = 14 }: { children: ReactNode; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      className="shrink-0"
    >
      {children}
    </svg>
  );
}

const BookIcon = () => (
  <Icon>
    <path d="M12 7v14" />
    <path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z" />
  </Icon>
);

const BriefcaseIcon = () => (
  <Icon>
    <path d="M16 20V4a2 2 0 0 0-2-2h-4a2 2 0 0 0-2 2v16" />
    <rect width="20" height="14" x="2" y="6" rx="2" />
  </Icon>
);

const GridIcon = () => (
  <Icon>
    <rect width="7" height="7" x="3" y="3" rx="1" />
    <rect width="7" height="7" x="14" y="3" rx="1" />
    <rect width="7" height="7" x="14" y="14" rx="1" />
    <rect width="7" height="7" x="3" y="14" rx="1" />
  </Icon>
);

const PullRequestIcon = () => (
  <Icon>
    <circle cx="18" cy="18" r="3" />
    <circle cx="6" cy="6" r="3" />
    <path d="M13 6h3a2 2 0 0 1 2 2v7" />
    <path d="M6 9v12" />
  </Icon>
);

const ArrowUpRightIcon = () => (
  <Icon size={16}>
    <path d="M7 7h10v10" />
    <path d="M7 17 17 7" />
  </Icon>
);

function GithubIcon() {
  return (
    <svg
      width={14}
      height={14}
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden="true"
      className="shrink-0"
    >
      <path d="M12 .5a11.5 11.5 0 0 0-3.64 22.41c.58.1.79-.25.79-.56v-2c-3.2.7-3.88-1.37-3.88-1.37-.53-1.34-1.29-1.7-1.29-1.7-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.71 1.26 3.37.96.1-.75.4-1.26.73-1.55-2.55-.29-5.24-1.28-5.24-5.68 0-1.26.45-2.28 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.11 3.05.74.81 1.19 1.83 1.19 3.09 0 4.41-2.69 5.39-5.26 5.67.41.36.78 1.06.78 2.14v3.17c0 .31.21.67.8.56A11.5 11.5 0 0 0 12 .5Z" />
    </svg>
  );
}

function XIcon() {
  return (
    <svg
      width={13}
      height={13}
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden="true"
      className="shrink-0"
    >
      <path d="M17.75 3h3.07l-6.7 7.66L22 21h-6.17l-4.83-6.32L5.47 21H2.4l7.17-8.2L2 3h6.33l4.37 5.77L17.75 3Zm-1.08 16.17h1.7L7.4 4.74H5.58l11.09 14.43Z" />
    </svg>
  );
}

type ExternalLink = {
  href: string;
  label: string;
  icon?: ReactNode;
  primary?: boolean;
};

const activities: ExternalLink[] = [
  { href: "https://s.conao3.com/", label: "ブログ (Conao3 Notes)", icon: <BookIcon />, primary: true },
  {
    href: "https://s.conao3.com/ja/portfolio/",
    label: "ポートフォリオ",
    icon: <BriefcaseIcon />,
    primary: true,
  },
  { href: "https://s.conao3.com/sites/", label: "公開ツール一覧", icon: <GridIcon /> },
  { href: "https://s.conao3.com/ja/contributions/", label: "OSS 貢献", icon: <PullRequestIcon /> },
  { href: "https://github.com/conao3", label: "GitHub", icon: <GithubIcon /> },
  { href: "https://x.com/conao_3", label: "X (@conao_3)", icon: <XIcon /> },
];

const sources: ExternalLink[] = [
  { href: "https://github.com/conao3/rust-ritsulint", label: "GitHub (Apache-2.0)" },
  { href: "https://laws.e-gov.go.jp/", label: "e-Gov 法令検索" },
  { href: "https://s.conao3.com/ja/privacy/", label: "プライバシーポリシー" },
];

const pill =
  "inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-[13px] font-medium transition-colors";
const pillPrimary =
  "border-blue-200 bg-blue-50 text-blue-900 data-[hovered]:bg-blue-100 dark:border-blue-900 dark:bg-blue-950/60 dark:text-blue-200 dark:data-[hovered]:bg-blue-900/60";
const pillDefault =
  "border-stone-300 bg-white text-stone-700 data-[hovered]:bg-stone-50 dark:border-stone-700 dark:bg-stone-800 dark:text-stone-200 dark:data-[hovered]:bg-stone-700";

export function Footer({ icon = "/icon.jpg" }: { icon?: string }) {
  return (
    <footer className="w-full border-t border-stone-200 bg-stone-100/70 dark:border-stone-800 dark:bg-stone-900/60">
      <div className="mx-auto max-w-4xl px-4 py-9">
        <div className="grid gap-8 md:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]">
          <section className="space-y-4">
            <div className="flex items-start gap-3">
              <img
                src={icon}
                alt="conao3"
                width={40}
                height={40}
                loading="lazy"
                className="size-10 shrink-0 rounded-full border border-stone-200 dark:border-stone-700"
              />
              <div>
                <p className="text-base font-semibold text-stone-900 dark:text-stone-100">conao3</p>
                <p className="mt-0.5 text-sm leading-6 text-stone-600 dark:text-stone-400">
                  バックエンドと Web 開発を中心に、OSS や開発ツールを制作しています。
                </p>
              </div>
            </div>
            <nav aria-label="作者の活動リンク" className="flex flex-wrap gap-2">
              {activities.map((link) => (
                <Link
                  key={link.href}
                  href={link.href}
                  target="_blank"
                  rel="noopener"
                  className={`${pill} ${link.primary ? pillPrimary : pillDefault} ${focusRing}`}
                >
                  {link.icon}
                  {link.label}
                </Link>
              ))}
            </nav>
          </section>
          <div className="space-y-5">
            <section>
              <Link
                href="https://s.conao3.com/blog/2026/2a0865"
                target="_blank"
                rel="noopener"
                className={`inline text-base leading-7 font-semibold text-stone-900 underline decoration-stone-400 underline-offset-4 data-[hovered]:decoration-stone-900 dark:text-stone-100 dark:decoration-stone-500 dark:data-[hovered]:decoration-stone-100 ${focusRing}`}
              >
                e-Govの法令8,986件を90秒で検査して、条文を読んで確かめた食い違いを43法令で出すritsulintを作った
                <span className="ml-1 inline-block align-[-3px]">
                  <ArrowUpRightIcon />
                </span>
              </Link>
              <p className="mt-1.5 text-sm leading-6 text-stone-600 dark:text-stone-400">
                Lean 4 による条文パーサと読み替え意味論の検証、全 8,986 法令の検査結果を解説しています。
              </p>
            </section>
            <ul className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-stone-600 dark:text-stone-400">
              {sources.map((link) => (
                <li key={link.href}>
                  <Link
                    href={link.href}
                    target="_blank"
                    rel="noopener"
                    className={`underline underline-offset-2 data-[hovered]:text-stone-900 dark:data-[hovered]:text-stone-100 ${focusRing}`}
                  >
                    {link.label}
                  </Link>
                </li>
              ))}
            </ul>
            <p className="text-xs leading-5 text-stone-500 dark:text-stone-400">
              ritsulint {report.Generator.Version} の検査結果 (基準日 {report.AsOf}、ソースの識別子{" "}
              {report.Generator.Source})
            </p>
          </div>
        </div>
      </div>
    </footer>
  );
}
