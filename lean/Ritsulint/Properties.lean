import Ritsulint.Core

/-!
# Properties of the functions the Rust crate runs

The theorems here are about definitions of `Ritsulint.Core` that leanfran compiles into the
crate, for every input.

- `parseKansuji_toKansuji`: `parseKansuji` reads every number from 1 to 9,999 back from the way
  `toKansuji` writes it. `toKansuji` is a writer defined here from the digits of the number.
- `unquoteAux_plain`, `unquoteAux_quotation`: `unquote` keeps a text without quotations as it is
  and puts one `〓` where a quotation stands, whatever the quoted words are.
- `stripParensAux_plain`, `stripParensAux_remark`: `stripParens` keeps a text without parentheses
  as it is and drops a parenthesized remark with its parentheses.
- `parseKansuji_bounds`, `kansujiOr0_lt`, `parseKansuji_unit_order`: a text read as a number gives
  one from 1 to 9,999, and a unit after the same or a smaller unit is not read as a number.
- `relativeRefs_bounds`, `relativeRefs_cons`: every reference is a stretch of the text, and the
  references of a text are those at its head and those of the rest.
- `rawClauses_plain`, `rawClauses_single`: a text without a quotation has no read-as clause, and
  `…中「A」とあるのは「B」` is one clause with `A` and `B` as written.
-/

namespace Ritsulint

/-- The kanji digit of a number from 1 to 9. -/
def kansujiDigitChar : Nat → Char
  | 1 => '一'
  | 2 => '二'
  | 3 => '三'
  | 4 => '四'
  | 5 => '五'
  | 6 => '六'
  | 7 => '七'
  | 8 => '八'
  | _ => '九'

/-- A digit at a unit: nothing for 0, the unit alone for 1, the digit and the unit otherwise. -/
def writeUnit (digit : Nat) (unit : Char) : List Char :=
  if digit = 0 then [] else if digit = 1 then [unit] else [kansujiDigitChar digit, unit]

/-- The digit of the ones. -/
def writeOnes (digit : Nat) : List Char :=
  if digit = 0 then [] else [kansujiDigitChar digit]

/-- A number below 10,000 in kanji numerals, as statutes write it: 2,358 is `二千三百五十八` and
1,110 is `千百十`. -/
def toKansuji (n : Nat) : List Char :=
  writeUnit (n / 1000 % 10) '千' ++ writeUnit (n / 100 % 10) '百' ++ writeUnit (n / 10 % 10) '十' ++
    writeOnes (n % 10)

theorem kansujiStep_digit (st : Nat × Nat) (c : Char) (digit : Nat)
    (h : kansujiDigit? c = some digit) :
    kansujiStep st c = if st.2 = 0 then some (st.1, digit) else none := by
  simp [kansujiStep, h]

theorem kansujiStep_unit (st : Nat × Nat) (c : Char) (value : Nat)
    (h : kansujiDigit? c = none ∧ kansujiUnit? c = some value) (hst : st.1 % (10 * value) = 0) :
    kansujiStep st c = some (st.1 + (if st.2 = 0 then 1 else st.2) * value, 0) := by
  simp [kansujiStep, h.1, h.2, hst]

theorem kansujiDigit?_kansujiDigitChar (digit : Nat) (h : 0 < digit ∧ digit < 10) :
    kansujiDigit? (kansujiDigitChar digit) = some digit := by
  have hcases : digit = 1 ∨ digit = 2 ∨ digit = 3 ∨ digit = 4 ∨ digit = 5 ∨ digit = 6 ∨
      digit = 7 ∨ digit = 8 ∨ digit = 9 := by omega
  rcases hcases with h | h | h | h | h | h | h | h | h <;> subst h <;> rfl

theorem foldlM_writeUnit (total digit value : Nat) (unit : Char) (hdigit : digit < 10)
    (hunit : kansujiDigit? unit = none ∧ kansujiUnit? unit = some value)
    (htotal : total % (10 * value) = 0) :
    (writeUnit digit unit).foldlM kansujiStep (total, 0) = some (total + digit * value, 0) := by
  unfold writeUnit
  by_cases h0 : digit = 0
  · simp [h0]
  · by_cases h1 : digit = 1
    · simp [h1, kansujiStep_unit (total, 0) _ _ hunit htotal]
    · have hchar := kansujiDigit?_kansujiDigitChar digit (by omega)
      simp [h0, h1, kansujiStep_digit _ _ _ hchar, kansujiStep_unit (total, digit) _ _ hunit htotal]

theorem foldlM_writeOnes (total digit : Nat) (hdigit : digit < 10) :
    (writeOnes digit).foldlM kansujiStep (total, 0) = some (total, digit) := by
  unfold writeOnes
  by_cases h0 : digit = 0
  · simp [h0]
  · have hchar := kansujiDigit?_kansujiDigitChar digit (by omega)
    simp [h0, kansujiStep_digit _ _ _ hchar]

theorem foldlM_toKansuji (n : Nat) :
    (toKansuji n).foldlM kansujiStep (0, 0) =
      some (n / 1000 % 10 * 1000 + n / 100 % 10 * 100 + n / 10 % 10 * 10, n % 10) := by
  unfold toKansuji
  simp only [List.foldlM_append, Option.bind_eq_bind]
  rw [foldlM_writeUnit 0 _ 1000 '千' (by omega) (by decide) (by omega)]
  simp only [Option.bind_some]
  rw [foldlM_writeUnit _ _ 100 '百' (by omega) (by decide) (by omega)]
  simp only [Option.bind_some]
  rw [foldlM_writeUnit _ _ 10 '十' (by omega) (by decide) (by omega)]
  simp only [Option.bind_some]
  rw [foldlM_writeOnes _ _ (by omega)]
  simp

/-- `parseKansuji` reads every number from 1 to 9,999 back from its kanji numeral. -/
theorem parseKansuji_toKansuji (n : Nat) (h : 0 < n ∧ n < 10000) :
    parseKansuji (toKansuji n) = some n := by
  have hfold := foldlM_toKansuji n
  cases hwritten : toKansuji n with
  | nil =>
    rw [hwritten] at hfold
    simp [List.foldlM] at hfold
    omega
  | cons c cs =>
    rw [hwritten] at hfold
    simp only [parseKansuji, hfold, Option.map_some]
    congr 1
    omega

/-- `kansujiOr0`, which the crate calls, reads every number from 1 to 9,999 back. -/
theorem kansujiOr0_toKansuji (n : Nat) (h : 0 < n ∧ n < 10000) :
    kansujiOr0 (String.ofList (toKansuji n)) = n := by
  simp [kansujiOr0, parseKansuji_toKansuji n h]

/-- What `kansujiStep` keeps: a total of tens below 10,000 and one digit. -/
theorem kansujiStep_invariant (st next : Nat × Nat) (c : Char)
    (hst : st.1 % 10 = 0 ∧ st.1 < 10000 ∧ st.2 < 10) (h : kansujiStep st c = some next) :
    next.1 % 10 = 0 ∧ next.1 < 10000 ∧ next.2 < 10 ∧ 0 < next.1 + next.2 := by
  have hdigit : ∀ d, kansujiDigit? c = some d → 0 < d ∧ d < 10 := by
    intro d hd
    unfold kansujiDigit? at hd
    split at hd <;> simp at hd <;> omega
  have hunit : ∀ u, kansujiUnit? c = some u → u = 10 ∨ u = 100 ∨ u = 1000 := by
    intro u hu
    unfold kansujiUnit? at hu
    split at hu <;> simp at hu <;> omega
  unfold kansujiStep at h
  split at h
  · rename_i d hd
    have := hdigit d hd
    split at h
    · cases h
      simp only
      omega
    · cases h
  · split at h
    · rename_i u hu
      split at h
      · rename_i hmod
        cases h
        simp only
        rcases hunit u hu with rfl | rfl | rfl <;> split <;> omega
      · cases h
    · cases h

theorem foldlM_kansujiStep_invariant (cs : List Char) :
    ∀ st last : Nat × Nat, (st.1 % 10 = 0 ∧ st.1 < 10000 ∧ st.2 < 10) →
      0 < st.1 + st.2 ∨ cs ≠ [] → cs.foldlM kansujiStep st = some last →
      last.1 % 10 = 0 ∧ last.1 < 10000 ∧ last.2 < 10 ∧ 0 < last.1 + last.2 := by
  induction cs with
  | nil =>
    intro st last hst hpos h
    simp [List.foldlM] at h
    subst h
    simp at hpos
    omega
  | cons c cs ih =>
    intro st last hst _ h
    rw [List.foldlM_cons] at h
    cases hstep : kansujiStep st c with
    | none => simp [hstep] at h
    | some next =>
      simp only [hstep, Option.bind_eq_bind, Option.bind_some] at h
      have hnext := kansujiStep_invariant st next c hst hstep
      exact ih next last ⟨hnext.1, hnext.2.1, hnext.2.2.1⟩ (Or.inl hnext.2.2.2) h

/-- Whatever text `parseKansuji` reads as a number, the number is from 1 to 9,999. -/
theorem parseKansuji_bounds (cs : List Char) (n : Nat) (h : parseKansuji cs = some n) :
    0 < n ∧ n < 10000 := by
  cases cs with
  | nil => simp [parseKansuji] at h
  | cons c cs =>
    simp only [parseKansuji, Option.map_eq_some_iff] at h
    obtain ⟨last, hfold, hsum⟩ := h
    have := foldlM_kansujiStep_invariant (c :: cs) (0, 0) last (by simp) (by simp) hfold
    omega

/-- A unit written after a numeral that holds the same or a smaller unit makes no numeral. -/
theorem parseKansuji_unit_order (n : Nat) (h : 10 ≤ n ∧ n < 10000) :
    parseKansuji (toKansuji n ++ ['千']) = none := by
  have hfold := foldlM_toKansuji n
  cases hwritten : toKansuji n with
  | nil =>
    rw [hwritten] at hfold
    simp [List.foldlM] at hfold
    omega
  | cons c cs =>
    rw [hwritten] at hfold
    have hunit : kansujiDigit? '千' = none ∧ kansujiUnit? '千' = some 1000 := by decide
    have hmod : ¬ (n / 1000 % 10 * 1000 + n / 100 % 10 * 100 + n / 10 % 10 * 10) % 10000 = 0 := by
      omega
    have hstep : kansujiStep (n / 1000 % 10 * 1000 + n / 100 % 10 * 100 + n / 10 % 10 * 10, n % 10)
        '千' = none := by
      simp [kansujiStep, hunit.1, hunit.2, hmod]
    simp only [List.cons_append, parseKansuji, Option.map_eq_none_iff]
    rw [← List.cons_append, List.foldlM_append, hfold]
    simp [hstep]

/-- `kansujiOr0`, which the crate calls, gives a number below 10,000 for every text. -/
theorem kansujiOr0_lt (text : String) : kansujiOr0 text < 10000 := by
  unfold kansujiOr0
  cases h : parseKansuji text.toList with
  | none => simp
  | some n => simpa using (parseKansuji_bounds _ n h).2

theorem unquoteAux_plain (cs : List Char) (h : ∀ c ∈ cs, c ≠ '「') :
    ∀ acc, unquoteAux cs 0 acc = acc.reverse ++ cs := by
  induction cs with
  | nil => intro acc; simp [unquoteAux]
  | cons c rest ih =>
    intro acc
    have hc : c ≠ '「' := h c (by simp)
    have hrest : ∀ c ∈ rest, c ≠ '「' := fun c hmem => h c (by simp [hmem])
    rw [unquoteAux.eq_5 _ _ _ hc, ih hrest]
    simp

theorem unquoteAux_prefix (a rest : List Char) (h : ∀ c ∈ a, c ≠ '「') :
    ∀ acc, unquoteAux (a ++ rest) 0 acc = unquoteAux rest 0 (a.reverse ++ acc) := by
  induction a with
  | nil => intro acc; rfl
  | cons c a ih =>
    intro acc
    have hc : c ≠ '「' := h c (by simp)
    have ha : ∀ c ∈ a, c ≠ '「' := fun c hmem => h c (by simp [hmem])
    rw [List.cons_append, unquoteAux.eq_5 _ _ _ hc, ih ha]
    simp

theorem unquoteAux_quoted (q rest : List Char) (h : ∀ c ∈ q, c ≠ '「' ∧ c ≠ '」') :
    ∀ depth acc, unquoteAux (q ++ rest) (depth + 1) acc = unquoteAux rest (depth + 1) acc := by
  induction q with
  | nil => intro depth acc; rfl
  | cons c q ih =>
    intro depth acc
    have hc := h c (by simp)
    have hq : ∀ c ∈ q, c ≠ '「' ∧ c ≠ '」' := fun c hmem => h c (by simp [hmem])
    rw [List.cons_append, unquoteAux.eq_6 _ _ _ _ hc.1 hc.2, ih hq]

/-- `unquote` keeps a text without quotations as it is. -/
theorem unquote_plain (cs : List Char) (h : ∀ c ∈ cs, c ≠ '「') :
    unquote (String.ofList cs) = String.ofList cs := by
  simp [unquote, unquoteAux_plain cs h]

/-- `unquote` reads a quotation as one `〓`, whatever the quoted words are. -/
theorem unquote_quotation (a q b : List Char) (ha : ∀ c ∈ a, c ≠ '「')
    (hq : ∀ c ∈ q, c ≠ '「' ∧ c ≠ '」') :
    unquote (String.ofList (a ++ '「' :: q ++ '」' :: b)) =
      unquote (String.ofList (a ++ '〓' :: b)) := by
  simp only [unquote, String.toList_ofList]
  rw [List.append_assoc, unquoteAux_prefix a _ ha, unquoteAux_prefix a _ ha]
  rw [List.cons_append, unquoteAux.eq_2, unquoteAux_quoted q _ hq, unquoteAux.eq_4,
    unquoteAux.eq_5 _ _ _ (by decide)]

theorem stripParensAux_plain (cs : List Char) (h : ∀ c ∈ cs, c ≠ '（') :
    ∀ acc, stripParensAux cs 0 acc = acc.reverse ++ cs := by
  induction cs with
  | nil => intro acc; simp [stripParensAux]
  | cons c rest ih =>
    intro acc
    have hc : c ≠ '（' := h c (by simp)
    have hrest : ∀ c ∈ rest, c ≠ '（' := fun c hmem => h c (by simp [hmem])
    rw [stripParensAux.eq_4 _ _ _ hc, ih hrest]
    simp

theorem stripParensAux_prefix (a rest : List Char) (h : ∀ c ∈ a, c ≠ '（') :
    ∀ acc, stripParensAux (a ++ rest) 0 acc = stripParensAux rest 0 (a.reverse ++ acc) := by
  induction a with
  | nil => intro acc; rfl
  | cons c a ih =>
    intro acc
    have hc : c ≠ '（' := h c (by simp)
    have ha : ∀ c ∈ a, c ≠ '（' := fun c hmem => h c (by simp [hmem])
    rw [List.cons_append, stripParensAux.eq_4 _ _ _ hc, ih ha]
    simp

theorem stripParensAux_remark (q rest : List Char) (h : ∀ c ∈ q, c ≠ '（' ∧ c ≠ '）') :
    ∀ depth acc,
      stripParensAux (q ++ rest) (depth + 1) acc = stripParensAux rest (depth + 1) acc := by
  induction q with
  | nil => intro depth acc; rfl
  | cons c q ih =>
    intro depth acc
    have hc := h c (by simp)
    have hq : ∀ c ∈ q, c ≠ '（' ∧ c ≠ '）' := fun c hmem => h c (by simp [hmem])
    rw [List.cons_append, stripParensAux.eq_5 _ _ _ _ hc.1 hc.2, ih hq]

/-- `stripParens` keeps a text without parentheses as it is. -/
theorem stripParens_plain (cs : List Char) (h : ∀ c ∈ cs, c ≠ '（') :
    stripParens (String.ofList cs) = String.ofList cs := by
  simp [stripParens, stripParensAux_plain cs h]

/-- `stripParens` drops a parenthesized remark with its parentheses, whatever the remark is. -/
theorem stripParens_remark (a q b : List Char) (ha : ∀ c ∈ a, c ≠ '（')
    (hq : ∀ c ∈ q, c ≠ '（' ∧ c ≠ '）') :
    stripParens (String.ofList (a ++ '（' :: q ++ '）' :: b)) =
      stripParens (String.ofList (a ++ b)) := by
  simp only [stripParens, String.toList_ofList]
  rw [List.append_assoc, stripParensAux_prefix a _ ha, stripParensAux_prefix a _ ha]
  rw [List.cons_append, stripParensAux.eq_2, stripParensAux_remark q _ hq, stripParensAux.eq_3]

theorem span_loop_length (p : Char → Bool) (cs : List Char) :
    ∀ acc, (List.span.loop p cs acc).1.length + (List.span.loop p cs acc).2.length =
      acc.length + cs.length := by
  induction cs with
  | nil => intro acc; simp [List.span.loop]
  | cons c cs ih =>
    intro acc
    unfold List.span.loop
    split
    · rw [ih]
      simp only [List.length_cons]
      omega
    · simp

theorem span_length (p : Char → Bool) (cs : List Char) :
    (cs.span p).1.length + (cs.span p).2.length = cs.length := by
  simpa [List.span] using span_loop_length p cs []

theorem numeral_length (cs rest : List Char) (n k : Nat) (h : numeral cs = some (n, rest, k)) :
    k + rest.length = cs.length := by
  simp only [numeral, Option.map_eq_some_iff] at h
  obtain ⟨_, _, h⟩ := h
  simp only [Prod.mk.injEq] at h
  obtain ⟨_, rfl, rfl⟩ := h
  exact span_length isKansuji cs

theorem branches_length (fuel : Nat) :
    ∀ (cs : List Char) (acc : List Nat), (branches fuel cs acc).2.length ≤ cs.length := by
  induction fuel with
  | zero => intro cs acc; simp [branches]
  | succ fuel ih =>
    intro cs acc
    cases cs with
    | nil => simp [branches]
    | cons c cs =>
      by_cases hc : c = 'の'
      · subst hc
        have hspan := span_length isKansuji cs
        simp only [branches]
        cases parseKansuji (cs.span isKansuji).1 with
        | none => simp
        | some n =>
          have := ih (cs.span isKansuji).2 (n :: acc)
          simp only [List.length_cons]
          omega
      · simp [branches, hc]

/-- Every reference `relAt` reads has a length above 0 and ends within the text. -/
theorem relAt_bounds (cs : List Char) :
    ∀ x ∈ relAt cs, 0 < x.2.2 ∧ x.2.2 ≤ cs.length := by
  intro x hx
  unfold relAt at hx
  split at hx
  case h_1 rest | h_2 rest =>
    unfold articleParagraph at hx
    split at hx
    · rename_i h
      have := numeral_length _ _ _ _ h
      simp at hx this
      subst hx
      simp
      omega
    · simp at hx
  case h_3 rest =>
    split at hx
    · rename_i h
      have := numeral_length _ _ _ _ h
      simp at hx this
      rcases hx with rfl | rfl <;> simp <;> omega
    · simp at hx
      subst hx
      simp
  case h_10 rest _ _ _ _ _ _ =>
    unfold counted at hx
    split at hx
    · rename_i h
      have := numeral_length _ _ _ _ h
      simp at hx this
      subst hx
      simp
      omega
    · rename_i h
      have := numeral_length _ _ _ _ h
      simp at hx this
      subst hx
      simp
      omega
    · simp at hx
  case h_11 rest =>
    unfold missingUnit at hx
    split at hx
    · rename_i n rest1 k h
      have h1 := numeral_length _ _ _ _ h
      have h2 := branches_length rest1.length rest1 []
      simp only at hx
      split at hx
      · rename_i rest3 heq
        rw [heq] at h2 hx
        simp only [List.length_cons] at h2 hx
        split at hx
        · rename_i h'
          have h3 := numeral_length _ _ _ _ h'
          simp at hx h3
          subst hx
          simp
          omega
        · rename_i h'
          have h3 := numeral_length _ _ _ _ h'
          simp at hx h3
          subst hx
          simp
          omega
        · simp at hx
      · simp at hx
    · simp at hx
  all_goals simp at hx
  all_goals subst hx; simp

theorem relScan_bounds (cs : List Char) :
    ∀ (pos : Nat) (acc : List RelRef), ∀ r ∈ relScan cs pos acc,
      r ∈ acc ∨ (0 < r.length ∧ r.offset + r.length ≤ pos + cs.length) := by
  induction cs with
  | nil => intro pos acc r hr; left; simpa [relScan] using hr
  | cons c rest ih =>
    intro pos acc r hr
    unfold relScan at hr
    rcases ih _ _ r hr with h | h
    · simp only [List.mem_append, List.mem_reverse, List.mem_map] at h
      rcases h with ⟨⟨kind, count, length⟩, hx, rfl⟩ | h
      · right
        have := relAt_bounds (c :: rest) _ hx
        simp only [List.length_cons] at this
        simp only [List.length_cons]
        omega
      · exact Or.inl h
    · right
      simp only [List.length_cons]
      omega

/-- Every reference `relativeRefs` gives is a stretch of the text: it has a length above 0 and
ends within the text, so the crate can cut it out by its offset and length. -/
theorem relativeRefs_bounds (text : String) :
    ∀ r ∈ relativeRefs text, 0 < r.length ∧ r.offset + r.length ≤ text.toList.length := by
  intro r hr
  rcases relScan_bounds text.toList 0 [] r hr with h | h
  · simp at h
  · simpa using h

theorem relScan_acc (cs : List Char) :
    ∀ (pos : Nat) (acc : List RelRef), relScan cs pos acc = acc.reverse ++ relScan cs pos [] := by
  induction cs with
  | nil => intro pos acc; simp [relScan]
  | cons c rest ih =>
    intro pos acc
    unfold relScan
    simp only
    rw [ih, ih (acc := _ ++ [])]
    simp

theorem relScan_shift (cs : List Char) :
    ∀ pos : Nat, relScan cs (pos + 1) [] =
      (relScan cs pos []).map fun r => { r with offset := r.offset + 1 } := by
  induction cs with
  | nil => intro pos; simp [relScan]
  | cons c rest ih =>
    intro pos
    unfold relScan
    simp only
    rw [relScan_acc rest (pos + 1 + 1), ih, relScan_acc rest (pos + 1) (_ ++ _)]
    simp

/-- `relativeRefs` reads a text character by character: the references that start at its head,
then those of the text after the first character, one further on. -/
theorem relativeRefs_cons (c : Char) (cs : List Char) :
    relativeRefs (String.ofList (c :: cs)) =
      ((relAt (c :: cs)).map fun x => ⟨x.1, x.2.1, 0, x.2.2⟩) ++
        (relativeRefs (String.ofList cs)).map fun r => { r with offset := r.offset + 1 } := by
  simp only [relativeRefs, String.toList_ofList]
  rw [← relScan_shift, relScan, relScan_acc]
  simp

theorem takeQuote_plain (q rest : List Char) (h : ∀ c ∈ q, c ≠ '「' ∧ c ≠ '」') :
    ∀ acc, takeQuote (q ++ '」' :: rest) 0 acc = some (acc.reverse ++ q, rest) := by
  induction q with
  | nil => intro acc; simp [takeQuote]
  | cons c q ih =>
    intro acc
    have hc := h c (by simp)
    have hq : ∀ c ∈ q, c ≠ '「' ∧ c ≠ '」' := fun c hmem => h c (by simp [hmem])
    rw [List.cons_append, takeQuote.eq_5 _ _ _ _ hc.1 (fun _ => hc.2) (fun _ _ => hc.2), ih hq]
    simp

theorem scan_plain (cs : List Char) (h : ∀ c ∈ cs, c ≠ '「') :
    ∀ fuel seg pend cur lead out, scan fuel cs seg pend cur lead out = out.reverse := by
  induction cs with
  | nil => intro fuel; cases fuel <;> simp [scan]
  | cons c cs ih =>
    intro fuel seg pend cur lead out
    have hc : c ≠ '「' := h c (by simp)
    have hcs : ∀ c ∈ cs, c ≠ '「' := fun c hmem => h c (by simp [hmem])
    cases fuel with
    | zero => simp [scan]
    | succ fuel =>
      by_cases hstop : c = '。'
      · subst hstop
        simp [scan, ih hcs]
      · rw [scan.eq_5 _ _ _ _ _ _ _ _ hstop hc, ih hcs]

theorem scan_scope (cs rest : List Char) (h : ∀ c ∈ cs, c ≠ '「' ∧ c ≠ '。') :
    ∀ fuel seg pend cur lead out,
      scan (cs.length + fuel) (cs ++ rest) seg pend cur lead out =
        scan fuel rest (cs.reverse ++ seg) pend (cs.reverse ++ cur) lead out := by
  induction cs with
  | nil => intro fuel; simp
  | cons c cs ih =>
    intro fuel seg pend cur lead out
    have hc := h c (by simp)
    have hcs : ∀ c ∈ cs, c ≠ '「' ∧ c ≠ '。' := fun c hmem => h c (by simp [hmem])
    rw [List.length_cons, show cs.length + 1 + fuel = (cs.length + fuel) + 1 by omega,
      List.cons_append, scan.eq_5 _ _ _ _ _ _ _ _ hc.2 hc.1, ih hcs]
    simp

/-- A text without a quotation has no read-as clause. -/
theorem rawClauses_plain (text : List Char) (h : ∀ c ∈ text, c ≠ '「') : rawClauses text = [] := by
  simp [rawClauses, scan_plain text h]

/-- `…中「A」とあるのは「B」` is one clause with the words before `中`, `A` and `B` as written,
whatever they are. -/
theorem rawClauses_single (scope quoted replacement : List Char)
    (hscope : ∀ c ∈ scope, c ≠ '「' ∧ c ≠ '。') (hquoted : ∀ c ∈ quoted, c ≠ '「' ∧ c ≠ '」')
    (hreplacement : ∀ c ∈ replacement, c ≠ '「' ∧ c ≠ '」') :
    rawClauses (scope ++ '中' :: '「' :: quoted ++
        "」とあるのは「".toList ++ replacement ++ ['」']) =
      [⟨scope, quoted, replacement, true, []⟩] := by
  have hlead : "」とあるのは「".toList = '」' :: ("とあるのは".toList ++ ['「']) := by decide
  have hprefix : ∀ rest, stripPrefix? "とあるのは".toList ("とあるのは".toList ++ rest) = some rest := by
    intro rest
    simp [stripPrefix?]
  have htext : scope ++ '中' :: '「' :: quoted ++ "」とあるのは「".toList ++ replacement ++ ['」'] =
      (scope ++ ['中']) ++ '「' :: (quoted ++ '」' :: ("とあるのは".toList ++
        '「' :: (replacement ++ '」' :: []))) := by
    rw [hlead]
    simp
  have hscope' : ∀ c ∈ scope ++ ['中'], c ≠ '「' ∧ c ≠ '。' := by
    intro c hc
    simp only [List.mem_append, List.mem_singleton] at hc
    rcases hc with hc | rfl
    · exact hscope c hc
    · decide
  rw [rawClauses, htext, List.length_append, scan_scope _ _ hscope', List.length_cons]
  simp only [scan, takeQuote_plain quoted _ hquoted, hprefix, dropOne, List.reverse_nil,
    List.nil_append]
  simp [takeQuote_plain replacement _ hreplacement, mkClause, scan]

end Ritsulint
