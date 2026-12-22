export type Piece = { text: string; kind: "same" | "differs" | "outside" };

const LIMIT = 400;

function pieces(chars: string[], kept: boolean[], margin: { before: number; after: number } | null): Piece[] {
  const first = kept.indexOf(true);
  const last = kept.lastIndexOf(true);
  const out: Piece[] = [];
  for (let i = 0; i < chars.length; i++) {
    const ch = chars[i] ?? "";
    const outside = margin !== null && (first === -1 || i < first - margin.before || i > last + margin.after);
    const kind = outside ? "outside" : kept[i] === true ? "same" : "differs";
    const tail = out.at(-1);
    if (tail !== undefined && tail.kind === kind) {
      tail.text += ch;
    } else {
      out.push({ text: ch, kind });
    }
  }
  return out;
}

export function compare(quoted: string, nearest: string): { quoted: Piece[]; nearest: Piece[] } {
  const quotedChars = Array.from(quoted);
  const nearestChars = Array.from(nearest);
  const n = quotedChars.length;
  const m = nearestChars.length;
  if (m === 0 || n > LIMIT || m > LIMIT) {
    return { quoted: [{ text: quoted, kind: "same" }], nearest: [{ text: nearest, kind: "same" }] };
  }
  const width = m + 1;
  const table = new Uint16Array((n + 1) * width);
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      table[i * width + j] =
        quotedChars[i] === nearestChars[j]
          ? (table[(i + 1) * width + j + 1] ?? 0) + 1
          : Math.max(table[(i + 1) * width + j] ?? 0, table[i * width + j + 1] ?? 0);
    }
  }
  const keptQuoted = Array.from({ length: n }, () => false);
  const keptNearest = Array.from({ length: m }, () => false);
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (quotedChars[i] === nearestChars[j]) {
      keptQuoted[i] = true;
      keptNearest[j] = true;
      i++;
      j++;
    } else if ((table[(i + 1) * width + j] ?? 0) >= (table[i * width + j + 1] ?? 0)) {
      i++;
    } else {
      j++;
    }
  }
  const before = Math.max(keptQuoted.indexOf(true), 0);
  const after = n - 1 - keptQuoted.lastIndexOf(true);
  return {
    quoted: pieces(quotedChars, keptQuoted, null),
    nearest: pieces(nearestChars, keptNearest, { before, after }),
  };
}
