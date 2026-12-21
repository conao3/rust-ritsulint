import Leanassay
import Ritsulint.Api
import Audit.Core

/-!
Generators of clauses over three characters, so that quoted words meet a random text often
enough to tell a broken function from the original. The import of `Audit.Core` makes Lake run the
two audits one after the other: run together they slow each other into timeouts.
-/

open Ritsulint.ReadAs Plausible

def smallWords : Gen (List Int) := do
  let n ← Gen.choose Nat 0 2 (by omega)
  let mut out := []
  for _ in [0:n.val + 1] do
    let x ← Gen.choose Nat 0 2 (by omega)
    out := (Int.ofNat x.val - 1) :: out
  pure out

instance : Shrinkable (Clause Int) := ⟨fun _ => []⟩

instance : Arbitrary (Clause Int) :=
  ⟨do
    let q ← smallWords
    let r ← smallWords
    pure ⟨q, r⟩⟩

/-- The two reading results of the swap example, both of which constrain `pick` and `segs`. -/
private theorem swapReadings {α : Type} [DecidableEq α] (x y : α) (h : x ≠ y) :
    applyAll [⟨[x], [y]⟩, ⟨[y], [x]⟩] [x, y] = [y, x]
      ∧ applySeq [⟨[x], [y]⟩, ⟨[y], [x]⟩] [x, y] = [x, x] :=
  ⟨(swap_differs x y h).1, (swap_differs x y h).2.1⟩

#assay Ritsulint.ReadAs.starts using
  apply_quoted swap_differs crossing_differs pick_longer pick_first independent_apart
  independent_same_words apply_of_not_occurs vacuous_of_absent

#assay Ritsulint.ReadAs.pick using
  apply_cons apply_quoted apply_noStart apply_clean apply_applyAll swapReadings crossing_differs
  pick_longer pick_first independent_apart independent_same_words apply_of_not_occurs vacuous_of_absent

#assay Ritsulint.ReadAs.segs using
  segs_append applyAll_nil_aux applyAll_nil apply_cons apply_quoted apply_noStart apply_clean
  apply_applyAll applySeq_eq_applyAll_rev applySeq_eq_applyAll swapReadings crossing_differs
  independent_apart independent_same_words apply_of_not_occurs vacuous_of_absent

#assay Ritsulint.ReadAs.applyAll
#assay Ritsulint.ReadAs.applySeq
#assay Ritsulint.ReadAs.rightToLeft

#assay Ritsulint.ReadAs.noStart using
  apply_noStart apply_clean apply_applyAll applySeq_eq_applyAll_rev applySeq_eq_applyAll
  swap_differs independent_apart independent_same_words

#assay Ritsulint.ReadAs.clean using
  cleanScan_eq apply_clean apply_applyAll applySeq_eq_applyAll_rev applySeq_eq_applyAll
  swap_differs independent_apart independent_same_words

#assay Ritsulint.ReadAs.step
#assay Ritsulint.ReadAs.independentRev
