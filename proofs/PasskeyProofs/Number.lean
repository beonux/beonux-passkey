-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `coordinate` in `src/tpm/mod.rs` and `number` in
`src/tpm/signature.rs`: zeros in front come and go, the number stays. -/

namespace Number

abbrev Bytes := List UInt8

/-- The number that bytes stand for, the highest byte first. -/
def value (bytes : Bytes) : Nat := bytes.foldl (fun sum byte => sum * 256 + byte.toNat) 0

theorem value_zero (bytes : Bytes) : value (0 :: bytes) = value bytes := by simp [value]

/-- `coordinate`: zeros in front, up to 32 bytes. -/
def pad (digits : Bytes) : Option Bytes :=
  if digits.length ≤ 32 then some (List.replicate (32 - digits.length) 0 ++ digits) else none

theorem value_zeros (count : Nat) (digits : Bytes) :
    value (List.replicate count 0 ++ digits) = value digits := by
  induction count with
  | zero => simp
  | succ count ih => rw [List.replicate_succ, List.cons_append, value_zero, ih]

/-- A coordinate has 32 bytes and is the number that the TPM gave. -/
theorem pad_right (digits padded : Bytes) (h : pad digits = some padded) :
    padded.length = 32 ∧ value padded = value digits := by
  unfold pad at h
  split at h
  · simp only [Option.some.injEq] at h
    subst h
    exact ⟨by simp; omega, value_zeros _ _⟩
  · simp at h

/-- `number`: no zeros in front, but for the last byte. -/
def strip : Bytes → Bytes
  | 0 :: next :: rest => strip (next :: rest)
  | bytes => bytes

/-- `number`: one zero in front when the first bit is set. -/
def der (bytes : Bytes) : Bytes :=
  match strip bytes with
  | first :: rest => if first < 0x80 then first :: rest else 0 :: first :: rest
  | [] => []

theorem value_strip (bytes : Bytes) : value (strip bytes) = value bytes := by
  fun_induction strip bytes with
  | case1 next rest ih => rw [ih, value_zero]
  | case2 => rfl

/-- The number in the signature is the one that the TPM gave. -/
theorem value_der (bytes : Bytes) : value (der bytes) = value bytes := by
  rw [← value_strip bytes]
  unfold der
  split
  · next first rest h =>
    rw [h]
    split
    · rfl
    · exact value_zero _
  · next h => rw [h]

/-- DER reads a set first bit as "below zero"; it is never set. -/
theorem der_above_zero (bytes rest : Bytes) (first : UInt8) (h : der bytes = first :: rest) :
    first < 0x80 := by
  unfold der at h
  split at h
  · split at h
    · next small => simp only [List.cons.injEq] at h; exact h.1 ▸ small
    · simp only [List.cons.injEq] at h; rw [← h.1]; decide
  · simp at h

end Number
