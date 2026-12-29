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

/-- For all sixteen cases, `offered` answers yes exactly when the passkey was
made for the website that asks, and the website named it or takes any that can
be found. So a passkey of another website is never offered. -/
def tells (program : Program) : Prop :=
  ∃ id, Named program "rust-path-v1::offered" id ∧
    ∀ same named any discoverable : Bool,
      ∃ yes : Bool,
        Returns program id [.bool same, .bool named, .bool any, .bool discoverable] (.bool yes) ∧
        (yes = true ↔ same = true ∧ (named = true ∨ any = true ∧ discoverable = true))

/-- What Anneal must establish. Nothing is asked of callers for safety. -/
def specs : Specs := ⟨fun _ _ => True, tells⟩

end Spec

end
