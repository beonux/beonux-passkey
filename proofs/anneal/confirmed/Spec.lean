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

/-- For all eight cases, `confirmed` answers yes exactly when polkit allows
the action, needs nothing more, and the person is still in front of the
screen. -/
def tells (program : Program) : Prop :=
  ∃ id, Named program "rust-path-v1::confirmed" id ∧
    ∀ allowed open_ present : Bool,
      ∃ yes : Bool, Returns program id [.bool allowed, .bool open_, .bool present] (.bool yes) ∧
        (yes = true ↔ allowed = true ∧ open_ = false ∧ present = true)

/-- What Anneal must establish. Nothing is asked of callers for safety. -/
def specs : Specs := ⟨fun _ _ => True, tells⟩

end Spec

end
