-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `src/tpm/wire.rs`: reading never goes past the end, and what was
written comes back. -/

namespace Reader

abbrev Bytes := List UInt8

/-- `Reader::take`: what is taken and what is left, or nothing. -/
def take (count : Nat) (rest : Bytes) : Option (Bytes × Bytes) :=
  if count ≤ rest.length then some (rest.take count, rest.drop count) else none

/-- Taking works exactly when enough is left. Then it gives that many bytes,
and together with the rest they are all there was. -/
theorem take_iff (count : Nat) (rest taken left : Bytes) :
    take count rest = some (taken, left) ↔ taken ++ left = rest ∧ taken.length = count := by
  unfold take
  constructor
  · intro h
    split at h
    · next enough =>
      simp only [Option.some.injEq, Prod.mk.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      exact ⟨List.take_append_drop _ _, by simp [Nat.min_eq_left enough]⟩
    · simp at h
  · rintro ⟨rfl, rfl⟩
    simp

/-- `Reader::sized` after `sized`: the length in two bytes, then the text. -/
def write (text : Bytes) : Option Bytes :=
  if text.length < 65536 then
    some (UInt8.ofNat (text.length / 256) :: UInt8.ofNat (text.length % 256) :: text)
  else none

def read : Bytes → Option (Bytes × Bytes)
  | high :: low :: rest => take (high.toNat * 256 + low.toNat) rest
  | _ => none

/-- What was written with its length comes back, whatever follows it. -/
theorem read_write (text after written : Bytes) (h : write text = some written) :
    read (written ++ after) = some (text, after) := by
  unfold write at h
  split at h
  · next short =>
    simp only [Option.some.injEq] at h
    subst h
    have high : text.length / 256 < 256 := by omega
    have low : text.length % 256 < 256 := by omega
    simp only [List.cons_append, read, UInt8.toNat_ofNat', Nat.reducePow,
      Nat.mod_eq_of_lt high, Nat.mod_eq_of_lt low]
    exact (take_iff _ _ _ _).2 ⟨rfl, by omega⟩
  · simp at h

end Reader
