-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `src/service/run.rs`: a packet that is served was sent to the
security key that is shown now, never to one from before a change of the
person at the screen. -/

namespace Shown

/-- What waits to be read, in order. A packet carries the number of the key it
was sent to; the service cannot see that number. -/
inductive Item where
  | started
  | packet (key : Nat)
deriving DecidableEq

/-- `key` counts the keys that were made. -/
structure State where
  key : Nat := 1
  starting : Bool := true
  stale : Bool := false
  queue : List Item := []

/-- The key is there for programs once Linux has said so. -/
def there (state : State) : Prop := state.starting = false ∨ .started ∈ state.queue

inductive Step : State → State → Prop where
  /-- Linux says that the new key is there, once for each key. -/
  | starts (state : State) (h : ¬there state) :
      Step state { state with queue := state.queue ++ [.started] }
  /-- A program sends to the key that is shown. -/
  | sends (state : State) (h : there state) :
      Step state { state with queue := state.queue ++ [.packet state.key] }
  /-- Somebody else is at the screen. -/
  | changes (state : State) : Step state { state with stale := true }
  /-- The service reads that the key is there. -/
  | reads (state : State) (rest : List Item) (h : state.queue = .started :: rest) :
      Step state { state with queue := rest, starting := false }
  /-- It throws a packet away: for an earlier key, or from an earlier person. -/
  | drops (state : State) (key : Nat) (rest : List Item) (h : state.queue = .packet key :: rest) :
      Step state { state with queue := rest }
  /-- It takes the key away and makes a new one, never while one starts. -/
  | renews (state : State) (h : state.starting = false) :
      Step state { state with key := state.key + 1, starting := true, stale := false }

/-- When the service serves the packet in front. -/
def serves (state : State) (key : Nat) : Prop :=
  state.starting = false ∧ state.stale = false ∧ ∃ rest, state.queue = .packet key :: rest

/-- What is in the queue: old packets until the key is there, then only
packets for it. -/
def Right (key : Nat) : Bool → List Item → Prop
  | _, [] => True
  | true, .started :: rest => Right key false rest
  | true, .packet _ :: rest => Right key true rest
  | false, .started :: _ => False
  | false, .packet sent :: rest => sent = key ∧ Right key false rest

theorem right_of_sent {key : Nat} {starting : Bool} {queue : List Item}
    (right : Right key starting queue) (h : starting = false ∨ .started ∈ queue) :
    Right key starting (queue ++ [.packet key]) := by
  induction queue generalizing starting with
  | nil => cases starting <;> simp_all [Right]
  | cons item rest ih => cases starting <;> cases item <;> simp_all [Right]

theorem right_of_started {key : Nat} : ∀ {queue : List Item},
    Right key true queue → .started ∉ queue → Right key true (queue ++ [.started])
  | [], _, _ => by simp [Right]
  | .started :: _, _, h => by simp at h
  | .packet _ :: rest, right, h => right_of_started (queue := rest) right (by simpa using h)

/-- What waited for a key that is gone is old for every later one. -/
theorem right_of_old {key next : Nat} : ∀ {queue : List Item},
    Right key false queue → Right next true queue
  | [], _ => by simp [Right]
  | .started :: _, right => right.elim
  | .packet _ :: rest, right => right_of_old (queue := rest) right.2

theorem kept {before after : State} (step : Step before after)
    (right : Right before.key before.starting before.queue) :
    Right after.key after.starting after.queue := by
  cases step with
  | starts h =>
    simp only [there, not_or, Bool.not_eq_false] at h
    rw [h.1] at right
    simpa [h.1] using right_of_started right h.2
  | sends h => exact right_of_sent right h
  | changes => exact right
  | reads rest h =>
    rw [h] at right
    cases s : before.starting <;> rw [s] at right <;> simp_all [Right]
  | drops key rest h =>
    rw [h] at right
    cases s : before.starting <;> rw [s] at right <;> simp_all [Right]
  | renews h =>
    rw [h] at right
    exact right_of_old right

/-- Everything that can happen from the first key on. -/
inductive Reached : State → Prop where
  | first : Reached {}
  | next {before after : State} : Reached before → Step before after → Reached after

theorem right_always {state : State} (reached : Reached state) :
    Right state.key state.starting state.queue := by
  induction reached with
  | first => trivial
  | next _ step ih => exact kept step ih

/-- A packet that is served was sent to the key that is shown now, and nobody
else came to the screen since that key was made. -/
theorem served_is_for_this_key {state : State} (reached : Reached state) {key : Nat}
    (h : serves state key) : key = state.key ∧ state.stale = false := by
  obtain ⟨starting, stale, rest, queue⟩ := h
  have right := right_always reached
  rw [starting, queue] at right
  exact ⟨right.1, stale⟩

end Shown
