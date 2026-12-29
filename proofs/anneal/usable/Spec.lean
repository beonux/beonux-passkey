-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

module
prelude
public import Trusted.MirSemantics

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

/-- `id` is the number Anneal gave the function called `name`. -/
def Named (program : Program) (name : String) (id : Nat) : Prop :=
  ∃ body, Trusted.MirSemantics.getElem? program.bodies id = some body ∧
    body.identity = name

/-- Given `args`, function `id` returns `result`. -/
def Returns (program : Program) (id : Nat) (args : List Val) (result : Val) : Prop :=
  Behavior (entryProgForBody program id) { args := args }
    (.returned ⟨result, ⟨[]⟩⟩)

/-- A `u32` holding `n`. -/
def number (n : Nat) : Val := .scalar ⟨.i32, false, BitVec.ofNat 128 n⟩

/-- For all three numbers, `usable` answers yes exactly when as many bytes came
as the answer says, and the TPM said yes. -/
def tells (program : Program) : Prop :=
  ∃ id, Named program "rust-path-v1::usable" id ∧
    ∀ said came code : Nat, said < 2 ^ 32 → came < 2 ^ 32 → code < 2 ^ 32 →
      ∃ yes : Bool, Returns program id [number said, number came, number code] (.bool yes) ∧
        (yes = true ↔ said = came ∧ code = 0)

/-- What Anneal must establish. Nothing is asked of callers for safety. -/
def specs : Specs := ⟨fun _ _ => True, tells⟩

end Spec

end
