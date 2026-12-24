import Leanassay
import Ritsulint.Properties
import Audit.ReadAs

/-!
Texts over the characters that references and read-as clauses are written with, so that a random
text holds a reference often enough to tell a broken function from the original. The import of
`Audit.ReadAs` makes Lake run the audits one after the other.
-/

open Ritsulint Plausible

def referenceChars : List Char := "前次各条項号第一二十の".toList

def referenceText : Gen (List Char) := do
  let n ← Gen.choose Nat 0 7 (by omega)
  let mut out := []
  for _ in [0:n.val] do
    let i ← Gen.choose Nat 0 10 (by omega)
    out := referenceChars.getD i.val '条' :: out
  pure out

structure ReferenceText where
  chars : List Char
deriving Repr

instance : Shrinkable ReferenceText := ⟨fun _ => []⟩
instance : Arbitrary ReferenceText := ⟨do pure ⟨← referenceText⟩⟩

private theorem references_bounds (t : ReferenceText) :
    ((relativeRefs (String.ofList t.chars)).all fun r =>
      decide (0 < r.length ∧ r.offset + r.length ≤ t.chars.length)) = true := by
  rw [List.all_eq_true]
  intro r hr
  simpa using relativeRefs_bounds (String.ofList t.chars) r hr

private theorem references_cons (t : ReferenceText) :
    relativeRefs (String.ofList ('前' :: t.chars)) =
      ((relAt ('前' :: t.chars)).map fun x => ⟨x.1, x.2.1, 0, x.2.2⟩) ++
        (relativeRefs (String.ofList t.chars)).map fun r => { r with offset := r.offset + 1 } :=
  relativeRefs_cons '前' t.chars

#assay Ritsulint.relScan Ritsulint.relativeRefs using references_bounds references_cons
#assay Ritsulint.takeQuote Ritsulint.scan Ritsulint.rawClauses using
  Ritsulint.rawClauses_single
