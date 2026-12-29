-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `src/service/mod.rs`: no signature that says "the person was
asked" leaves without a yes. -/

namespace Service

/-- What can happen. `yes` and `no` are answers of the person; `begin` is a
request that needs one. -/
inductive Event where
  | begin (request : Nat)
  | look
  | next
  | yes
  | no
  | cancel
  | forget
  | late
deriving DecidableEq

/-- The request that waits, and how many other accounts may still follow. -/
structure State where
  open_ : Option Nat := none
  others : Nat := 0

/-- What is signed: a silent look, or a sign-in after the person was asked. -/
inductive Signed where
  | silent
  | verified
deriving DecidableEq

/-- One step. `accounts` is how many accounts the website has here. -/
def step (accounts : Nat) (state : State) : Event → State × Option Signed
  | .begin request =>
    match state.open_ with
    | some _ => (state, none)
    | none => ({ open_ := some request, others := 0 }, none)
  | .look =>
    match state.open_ with
    | some _ => (state, none)
    | none => ({ state with others := 0 }, some .silent)
  | .next =>
    match state.open_, state.others with
    | none, others + 1 => ({ state with others := others }, some .verified)
    | none, 0 => (state, none)
    | some _, _ => (state, none)
  | .yes =>
    match state.open_ with
    | some _ => ({ open_ := none, others := accounts - 1 }, some .verified)
    | none => (state, none)
  | .no | .cancel | .forget | .late => ({ state with open_ := none }, none)

/-- All that is signed while `events` happen. -/
def run (accounts : Nat) (state : State) : List Event → List Signed
  | [] => []
  | event :: events =>
    let (state, signed) := step accounts state event
    signed.toList ++ run accounts state events

theorem no_others {accounts : Nat} {state : State} {event : Event} (h : event ≠ .yes)
    (none_ : state.others = 0) :
    (step accounts state event).1.others = 0 ∧ (step accounts state event).2 ≠ some .verified := by
  cases event <;> simp_all [step] <;> split <;> simp_all

/-- Whatever the browsers send, in any order: without a yes there is no
signature that says the person was asked. -/
theorem nothing_without_yes (accounts : Nat) (events : List Event) (h : .yes ∉ events)
    (state : State) (none_ : state.others = 0) : .verified ∉ run accounts state events := by
  induction events generalizing state with
  | nil => simp [run]
  | cons event events ih =>
    simp only [List.mem_cons, not_or] at h
    obtain ⟨others, signed⟩ := no_others (accounts := accounts) (Ne.symm h.1) none_
    simp only [run, List.mem_append, Option.mem_toList, not_or]
    exact ⟨signed, ih h.2 _ others⟩

/-- One yes is for one request: a second yes signs nothing. -/
theorem yes_once (accounts : Nat) (state : State) :
    (step accounts (step accounts state .yes).1 .yes).2 = none := by
  cases h : state.open_ <;> simp [step, h]

/-- After a request was cancelled, refused or too late, a yes signs nothing. -/
theorem yes_after_end (accounts : Nat) (state : State) {event : Event}
    (h : event ∈ [Event.no, .cancel, .forget, .late]) :
    (step accounts (step accounts state event).1 .yes).2 = none := by
  simp only [List.mem_cons, List.not_mem_nil, or_false] at h
  rcases h with rfl | rfl | rfl | rfl <;> simp [step]

end Service
