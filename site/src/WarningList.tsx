import { useEffect, useMemo, useState } from "react";
import {
  Input,
  Label,
  Link,
  ListBox,
  ListBoxItem,
  Popover,
  SearchField,
  Select,
  SelectValue,
  ToggleButton,
  ToggleButtonGroup,
  Button,
  type Key,
} from "react-aria-components";

import {
  type Confidence,
  type Rule,
  type Warning,
  confidenceLabel,
  confidenceNote,
  lawKind,
  originText,
  origins,
  report,
  ruleLabel,
  ruleNote,
  rules,
} from "./data";
import {
  confidences,
  decodeHashId,
  defaultFilters,
  kinds,
  matchesQuery,
  readFilters,
  withHashConfidence,
  writeFilters,
} from "./format";
import { WarningBody, focusRing } from "./WarningBody";

const order: Record<Confidence, number> = { high: 0, medium: 1, low: 2 };

const badge: Record<Confidence, string> = {
  high: "bg-red-100 text-red-900 dark:bg-red-950 dark:text-red-200",
  medium: "bg-amber-100 text-amber-900 dark:bg-amber-950 dark:text-amber-200",
  low: "bg-stone-200 text-stone-700 dark:bg-stone-700 dark:text-stone-200",
};

function Card({ warning }: { warning: Warning }) {
  const origin = origins.get(warning.Id);
  return (
    <li
      id={warning.Id}
      className="scroll-mt-4 rounded-lg border border-stone-200 bg-white p-4 [contain-intrinsic-size:auto_220px] [content-visibility:auto] dark:border-stone-700 dark:bg-stone-800"
    >
      <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
        <span className={`rounded px-1.5 py-0.5 text-xs font-semibold ${badge[warning.Confidence]}`}>
          確度 {confidenceLabel[warning.Confidence]}
        </span>
        <span className="rounded border border-stone-300 px-1.5 py-0.5 text-xs text-stone-600 dark:border-stone-600 dark:text-stone-300">
          {ruleLabel[warning.Rule]}
        </span>
        <Link
          href={`https://laws.e-gov.go.jp/law/${warning.LawId}`}
          target="_blank"
          rel="noreferrer"
          className={`font-semibold text-blue-800 underline decoration-blue-800/30 underline-offset-2 data-[hovered]:decoration-blue-800 dark:text-blue-300 ${focusRing}`}
        >
          {warning.LawTitle}
        </Link>
      </div>
      <WarningBody warning={warning} />
      {origin !== undefined && (
        <p className="mt-3 text-sm leading-6 text-stone-600 dark:text-stone-300">{originText(origin)}</p>
      )}
      <p className="mt-3 text-sm text-stone-500 dark:text-stone-400">
        <a href={`#${warning.Id}`} className="font-mono">
          {warning.Id}
        </a>
      </p>
    </li>
  );
}

/** The filters and every warning they select. */
export function WarningList() {
  const [filters, setFilters] = useState(() =>
    withHashConfidence(readFilters(), window.location.hash, report.Warnings),
  );
  const [pendingScrollId, setPendingScrollId] = useState(() => decodeHashId(window.location.hash));
  const { query, kind, rule } = filters;
  const shown = useMemo(() => new Set<Key>(filters.shown), [filters.shown]);
  const setQuery = (value: string) => setFilters((f) => ({ ...f, query: value }));
  const setKind = (value: Key) => setFilters((f) => ({ ...f, kind: String(value) }));
  const setRule = (value: Key) => setFilters((f) => ({ ...f, rule: String(value) }));
  const setShown = (keys: Set<Key>) =>
    setFilters((f) => ({ ...f, shown: confidences.filter((c) => keys.has(c)) }));

  useEffect(() => {
    const search = writeFilters(filters);
    if (search !== window.location.search) {
      window.history.replaceState(null, "", `${window.location.pathname}${search}${window.location.hash}`);
    }
  }, [filters]);

  useEffect(() => {
    if (pendingScrollId === "") {
      return;
    }
    document.getElementById(pendingScrollId)?.scrollIntoView();
    setPendingScrollId("");
  }, [pendingScrollId, filters.shown]);

  useEffect(() => {
    const restore = () => {
      setFilters(withHashConfidence(readFilters(), window.location.hash, report.Warnings));
      setPendingScrollId(decodeHashId(window.location.hash));
    };
    const onHashChange = () => {
      const id = decodeHashId(window.location.hash);
      setFilters((f) => withHashConfidence(f, window.location.hash, report.Warnings));
      if (id !== "") {
        setPendingScrollId(id);
      }
    };
    window.addEventListener("popstate", restore);
    window.addEventListener("hashchange", onHashChange);
    return () => {
      window.removeEventListener("popstate", restore);
      window.removeEventListener("hashchange", onHashChange);
    };
  }, []);

  const counts = useMemo(() => {
    const out: Record<Confidence, number> = { high: 0, medium: 0, low: 0 };
    for (const w of report.Warnings) {
      out[w.Confidence] += 1;
    }
    return out;
  }, []);

  const rows = useMemo(() => {
    const q = query.trim();
    return report.Warnings.filter(
      (w) =>
        shown.has(w.Confidence) &&
        (rule === "すべて" || w.Rule === rule) &&
        (kind === "すべて" || lawKind(w.LawId) === kind) &&
        matchesQuery(w, q),
    ).sort(
      (a, b) =>
        order[a.Confidence] - order[b.Confidence] ||
        rules.indexOf(a.Rule) - rules.indexOf(b.Rule) ||
        a.LawTitle.localeCompare(b.LawTitle, "ja") ||
        a.Id.localeCompare(b.Id),
    );
  }, [query, shown, kind, rule]);

  const byRule = useMemo(() => {
    const out = new Map<Rule, number>();
    for (const w of report.Warnings) {
      if (shown.has(w.Confidence)) {
        out.set(w.Rule, (out.get(w.Rule) ?? 0) + 1);
      }
    }
    return out;
  }, [shown]);

  const laws = useMemo(() => new Set(rows.map((w) => w.LawId)).size, [rows]);

  return (
    <>
      <section aria-label="絞り込み" className="mt-8 flex flex-wrap items-end gap-x-6 gap-y-4">
        <div>
          <span id="confidence-label" className="block text-sm text-stone-600 dark:text-stone-400">
            確度
          </span>
          <ToggleButtonGroup
            aria-labelledby="confidence-label"
            selectionMode="multiple"
            selectedKeys={shown}
            onSelectionChange={setShown}
            className="mt-1 flex"
          >
            {confidences.map((c) => (
              <ToggleButton
                key={c}
                id={c}
                className={`-ml-px h-9 border border-stone-300 bg-white px-3 text-[15px] first:ml-0 first:rounded-l-md last:rounded-r-md data-[hovered]:bg-stone-100 data-[selected]:border-stone-800 data-[selected]:bg-stone-800 data-[selected]:text-white dark:border-stone-600 dark:bg-stone-800 dark:data-[hovered]:bg-stone-700 dark:data-[selected]:border-stone-200 dark:data-[selected]:bg-stone-200 dark:data-[selected]:text-stone-900 ${focusRing} data-[focus-visible]:z-10`}
              >
                {confidenceLabel[c]} <span className="tabular-nums opacity-70">{counts[c]}</span>
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
        </div>
        <Select name="rule" selectedKey={rule} onSelectionChange={(k) => setRule(k ?? "すべて")}>
          <Label className="block text-sm text-stone-600 dark:text-stone-400">検査</Label>
          <Button
            className={`mt-1 flex h-9 w-64 items-center justify-between gap-2 rounded-md border border-stone-300 bg-white px-3 text-[15px] data-[hovered]:bg-stone-100 dark:border-stone-600 dark:bg-stone-800 dark:data-[hovered]:bg-stone-700 ${focusRing}`}
          >
            <SelectValue />
            <span aria-hidden="true" className="text-xs">
              ▾
            </span>
          </Button>
          <Popover className="w-(--trigger-width) rounded-md border border-stone-300 bg-white p-1 shadow-lg dark:border-stone-600 dark:bg-stone-800">
            <ListBox className="outline-none">
              {(["すべて", ...rules] as const).map((r) => (
                <ListBoxItem
                  key={r}
                  id={r}
                  textValue={r === "すべて" ? r : ruleLabel[r]}
                  className="flex cursor-default justify-between rounded px-2 py-1.5 text-[15px] text-stone-900 outline-none data-[focused]:bg-stone-100 data-[selected]:font-semibold dark:text-stone-100 dark:data-[focused]:bg-stone-700"
                >
                  {r === "すべて" ? r : ruleLabel[r]}
                  {r !== "すべて" && <span className="tabular-nums opacity-70">{byRule.get(r) ?? 0}</span>}
                </ListBoxItem>
              ))}
            </ListBox>
          </Popover>
        </Select>
        <Select name="kind" selectedKey={kind} onSelectionChange={(k) => setKind(k ?? "すべて")}>
          <Label className="block text-sm text-stone-600 dark:text-stone-400">法令の種類</Label>
          <Button
            className={`mt-1 flex h-9 w-40 items-center justify-between gap-2 rounded-md border border-stone-300 bg-white px-3 text-[15px] data-[hovered]:bg-stone-100 dark:border-stone-600 dark:bg-stone-800 dark:data-[hovered]:bg-stone-700 ${focusRing}`}
          >
            <SelectValue />
            <span aria-hidden="true" className="text-xs">
              ▾
            </span>
          </Button>
          <Popover className="w-(--trigger-width) rounded-md border border-stone-300 bg-white p-1 shadow-lg dark:border-stone-600 dark:bg-stone-800">
            <ListBox className="outline-none">
              {kinds.map((k) => (
                <ListBoxItem
                  key={k}
                  id={k}
                  className="cursor-default rounded px-2 py-1.5 text-[15px] text-stone-900 outline-none data-[focused]:bg-stone-100 data-[selected]:font-semibold dark:text-stone-100 dark:data-[focused]:bg-stone-700"
                >
                  {k}
                </ListBoxItem>
              ))}
            </ListBox>
          </Popover>
        </Select>
        <SearchField value={query} onChange={setQuery} className="min-w-48 flex-1">
          <Label className="block text-sm text-stone-600 dark:text-stone-400">法令名、引用の文言</Label>
          <Input
            name="q"
            placeholder="例: 施行規則"
            className={`mt-1 h-9 w-full rounded-md border border-stone-300 bg-white px-3 text-[15px] placeholder:text-stone-400 dark:border-stone-600 dark:bg-stone-800 [&::-webkit-search-cancel-button]:hidden ${focusRing}`}
          />
        </SearchField>
      </section>

      <ul className="mt-3 space-y-1 text-sm leading-6 text-stone-600 dark:text-stone-400">
        {confidences.map((c) => (
          <li key={c}>
            確度 {confidenceLabel[c]}: {confidenceNote[c]}
          </li>
        ))}
      </ul>

      {rule !== "すべて" && (
        <p className="mt-4 rounded-md bg-stone-100 px-3 py-2 text-base leading-7 text-stone-700 dark:bg-stone-800 dark:text-stone-300">
          {ruleLabel[rule as Rule]}: {ruleNote[rule as Rule]}
        </p>
      )}

      <p className="mt-6 text-base text-stone-700 dark:text-stone-300" aria-live="polite">
        {rows.length.toLocaleString()} 件、{laws.toLocaleString()} 法令
      </p>
      {rows.length === 0 ? (
        <div className="mt-3 rounded-lg border border-stone-200 bg-white p-6 text-center dark:border-stone-700 dark:bg-stone-800">
          <p className="text-base text-stone-700 dark:text-stone-300">条件に合う警告がありません。</p>
          <Button
            onPress={() => setFilters(defaultFilters)}
            className={`mt-3 inline-flex h-9 items-center rounded-md border border-stone-300 bg-stone-50 px-4 text-[15px] text-stone-800 data-[hovered]:bg-stone-100 dark:border-stone-600 dark:bg-stone-700 dark:text-stone-100 dark:data-[hovered]:bg-stone-600 ${focusRing}`}
          >
            絞り込みをリセット
          </Button>
        </div>
      ) : (
        <ol className="mt-3 space-y-3">
          {rows.map((w) => (
            <Card key={w.Id} warning={w} />
          ))}
        </ol>
      )}

      <p className="mt-8 text-sm leading-6 text-stone-500 dark:text-stone-400">
        法令のデータは e-Gov 法令検索の一括ダウンロードによります (基準日 {report.AsOf}
        )。条文の文言は各法令のリンク先で確かめられます。
      </p>
    </>
  );
}
