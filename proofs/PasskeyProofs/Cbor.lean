-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `head` and `Reader::number` in `src/cbor.rs`: a number is read
as it was written, and there is only one way to write it. -/

namespace Cbor

/-- How many bytes follow, and the code in the first byte. -/
def width (number : Nat) : Nat :=
  if number < 24 then 0
  else if number < 0x100 then 1
  else if number < 0x10000 then 2
  else if number < 0x100000000 then 4
  else 8

/-- The least number that needs this many bytes. -/
def least : Nat → Nat
  | 1 => 24
  | 2 => 0x100
  | 4 => 0x10000
  | 8 => 0x100000000
  | _ => 0

/-- `Reader::number`: `number` came in `count` bytes and is refused when it
would have fitted into fewer. -/
def accepted (count number : Nat) : Prop :=
  (count = 0 ∧ number < 24) ∨
    ((count = 1 ∨ count = 2 ∨ count = 4 ∨ count = 8) ∧ least count ≤ number ∧ number < 256 ^ count)

/-- For every number of 64 bits, the reader accepts exactly the width that the
writer chooses. -/
theorem accepted_iff (count number : Nat) (h : number < 2 ^ 64) :
    accepted count number ↔ count = width number := by
  unfold accepted width
  constructor
  · rintro (⟨rfl, small⟩ | ⟨rfl | rfl | rfl | rfl, low, high⟩)
    · simp [small]
    all_goals simp only [least] at low; simp only [Nat.reducePow] at high; (repeat' split) <;> omega
  · rintro rfl
    repeat' split
    · left; omega
    all_goals
      refine Or.inr ⟨by decide, ?_, ?_⟩ <;> simp only [least, Nat.reducePow] <;> omega

end Cbor
