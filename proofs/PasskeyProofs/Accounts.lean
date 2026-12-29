-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `src/list/store.rs` and `src/service/visit.rs`: whose passkeys
are shown and used, and when a list is erased. Accounts come and go, a number
is used again, homes come from backups, and the file with the accounts may be
cut at any moment. -/

namespace Accounts

/-- A home folder, known by the moment it was made. No two have the same. -/
abbrev Home := Nat

/-- What the service keeps for one number, and the world around it. -/
structure State where
  /-- The account with this number, by its home; none when it has no account. -/
  account : Option Home := none
  /-- The home is there: its disk is mounted. -/
  mounted : Bool := true
  /-- The file with the accounts can be read to its end. -/
  whole : Bool := true
  /-- The mark in front of the list, and whose passkeys are in it. -/
  list : Option (Home × List Home) := none
  /-- The passkeys that an administrator gave to a new home. -/
  given : List (Home × Home) := []

/-- `Store::read`: the list is used only for the home it was written for. -/
def used (state : State) : Option (List Home) :=
  match state.account, state.list with
  | some home, some (mark, passkeys) =>
    if state.whole && state.mounted && mark == home then some passkeys else none
  | _, _ => none

/-- `Kept::Earlier`: there is a list, of another home. -/
def earlier (state : State) : Prop :=
  ∃ home mark passkeys, state.account = some home ∧ state.list = some (mark, passkeys) ∧
    mark ≠ home ∧ state.whole = true ∧ state.mounted = true

/-- The state after an administrator gave the passkeys to this home. -/
def give (state : State) (home : Home) (passkeys : List Home) : State :=
  { state with
    list := some (home, passkeys)
    given := passkeys.map (fun maker => (maker, home)) ++ state.given }

inductive Step : State → State → Prop where
  /-- Accounts are made, removed, and moved to other homes. -/
  | accounts (state : State) (account : Option Home) : Step state { state with account }
  | mounts (state : State) (mounted : Bool) : Step state { state with mounted }
  | cuts (state : State) (whole : Bool) : Step state { state with whole }
  /-- The first passkey, after a yes. -/
  | first (state : State) (home : Home) (h : state.account = some home)
      (none : state.list = none) (whole : state.whole = true) (there : state.mounted = true) :
      Step state { state with list := some (home, [home]) }
  /-- One more, after a yes. -/
  | another (state : State) (home : Home) (passkeys : List Home)
      (h : state.account = some home) (own : used state = some passkeys) :
      Step state { state with list := some (home, home :: passkeys) }
  /-- One less, after a yes. -/
  | removes (state : State) (home gone : Home) (passkeys : List Home)
      (h : state.account = some home) (own : used state = some passkeys) :
      Step state { state with list := some (home, passkeys.erase gone) }
  /-- An administrator gives the list to the account of today. -/
  | adopts (state : State) (home mark : Home) (passkeys : List Home)
      (h : state.account = some home) (l : state.list = some (mark, passkeys))
      (e : earlier state) :
      Step state (give state home passkeys)
  /-- An administrator erases it. -/
  | erases (state : State) (e : earlier state) : Step state { state with list := none }
  /-- The service erases it by itself: `gone` in `src/list/gone.rs`. -/
  | tidies (state : State) (whole : state.whole = true) (gone : state.account = none) :
      Step state { state with list := none }

/-- Every passkey in the list was made at the home in the mark, or given. -/
def Right (state : State) : Prop :=
  ∀ mark passkeys, state.list = some (mark, passkeys) →
    ∀ maker ∈ passkeys, maker = mark ∨ (maker, mark) ∈ state.given

theorem used_iff {state : State} {passkeys : List Home} (h : used state = some passkeys) :
    ∃ home, state.account = some home ∧ state.list = some (home, passkeys) := by
  unfold used at h
  split at h
  · split at h
    · simp_all
    · simp at h
  · simp at h

theorem kept {before after : State} (step : Step before after) (right : Right before) :
    Right after := by
  cases step with
  | accounts | mounts | cuts => exact right
  | first home h none whole there =>
    intro mark passkeys l maker mem
    simp only [Option.some.injEq, Prod.mk.injEq] at l
    obtain ⟨rfl, rfl⟩ := l
    exact .inl (by simpa using mem)
  | another home old h own =>
    obtain ⟨home', h', l'⟩ := used_iff own
    obtain rfl : home = home' := by simpa using h.symm.trans h'
    intro mark passkeys l maker mem
    simp only [Option.some.injEq, Prod.mk.injEq] at l
    obtain ⟨rfl, rfl⟩ := l
    rcases List.mem_cons.mp mem with rfl | mem
    · exact .inl rfl
    · exact right _ _ l' maker mem
  | removes home gone old h own =>
    obtain ⟨home', h', l'⟩ := used_iff own
    obtain rfl : home = home' := by simpa using h.symm.trans h'
    intro mark passkeys l maker mem
    simp only [Option.some.injEq, Prod.mk.injEq] at l
    obtain ⟨rfl, rfl⟩ := l
    exact right _ _ l' maker (List.mem_of_mem_erase mem)
  | adopts home old passkeys h l' e =>
    intro mark now l maker mem
    simp only [give, Option.some.injEq, Prod.mk.injEq] at l
    obtain ⟨rfl, rfl⟩ := l
    exact .inr (List.mem_append_left _ (List.mem_map.mpr ⟨maker, mem, rfl⟩))
  | erases | tidies =>
    intro mark passkeys l
    simp at l

inductive Reached : State → Prop where
  | first : Reached {}
  | next {before after : State} : Reached before → Step before after → Reached after

theorem right_always {state : State} (reached : Reached state) : Right state := by
  induction reached with
  | first => intro _ _ l; simp at l
  | next _ step ih => exact kept step ih

/-- Whoever uses a passkey made it at the same home, or an administrator gave
it to them. -/
theorem used_is_own_or_given {state : State} (reached : Reached state) {passkeys : List Home}
    (h : used state = some passkeys) :
    ∃ home, state.account = some home ∧
      ∀ maker ∈ passkeys, maker = home ∨ (maker, home) ∈ state.given := by
  obtain ⟨home, account, list⟩ := used_iff h
  exact ⟨home, account, right_always reached home passkeys list⟩

/-- A list goes only when the account is known to be gone, or an administrator
decided about the list of an earlier account. -/
theorem erased_only_when_known {before after : State} (step : Step before after)
    (there : before.list ≠ none) (gone : after.list = none) :
    (before.whole = true ∧ before.account = none) ∨ earlier before := by
  cases step with
  | accounts | mounts | cuts => exact absurd gone there
  | first | another | removes => simp at gone
  | adopts => simp [give] at gone
  | erases e => exact .inr e
  | tidies whole none => exact .inl ⟨whole, none⟩

/-- A cut file or a missing disk erases nothing and shows nothing. -/
theorem nothing_when_unsure {state : State} (h : state.whole = false ∨ state.mounted = false) :
    used state = none := by
  unfold used
  split
  · rcases h with h | h <;> simp [h]
  · rfl

end Accounts
