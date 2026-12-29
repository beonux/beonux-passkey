-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

/-! A model of `packets` and `Link::more` in `src/hid.rs`: what is cut into
packets comes back whole, and it always fits. -/

namespace Packets

abbrev Bytes := List UInt8

/-- What the first packet holds, and each one after it. -/
def first : Nat := 57
def next : Nat := 59

/-- The parts of a message after the first packet. -/
def cut (rest : Bytes) : List Bytes :=
  if _h : rest = [] then []
  else rest.take next :: cut (rest.drop next)
termination_by rest.length
decreasing_by
  have : 0 < rest.length := List.length_pos_iff.mpr _h
  simp only [List.length_drop, next]; omega

/-- What arrives: each part is filled up with zeros to the size of a packet,
and the receiver keeps as many bytes as the first packet announced. -/
def fill (size : Nat) (part : Bytes) : Bytes := part ++ List.replicate (size - part.length) 0

def arrive (message : Bytes) : Bytes :=
  (fill first (message.take first) ++ ((cut (message.drop first)).map (fill next)).flatten).take
    message.length

theorem fill_full {size : Nat} {part : Bytes} (h : part.length = size) : fill size part = part := by
  simp [fill, h]

/-- The parts, filled up, begin with what was cut. -/
theorem cut_prefix (rest : Bytes) : rest <+: ((cut rest).map (fill next)).flatten := by
  fun_induction cut rest with
  | case1 => simp
  | case2 rest h ih =>
    simp only [List.map_cons, List.flatten_cons]
    by_cases full : next ≤ rest.length
    · rw [fill_full (by simp [Nat.min_eq_left full])]
      obtain ⟨after, e⟩ := ih
      exact ⟨after, by rw [← e, ← List.append_assoc, List.take_append_drop]⟩
    · have all : rest.take next = rest := List.take_of_length_le (by omega)
      rw [all, fill, List.append_assoc]
      exact List.prefix_append _ _

/-- Every message arrives as it was sent. -/
theorem arrive_same (message : Bytes) : arrive message = message := by
  have whole : message <+:
      fill first (message.take first) ++ ((cut (message.drop first)).map (fill next)).flatten := by
    by_cases full : first ≤ message.length
    · rw [fill_full (by simp [Nat.min_eq_left full])]
      obtain ⟨after, e⟩ := cut_prefix (message.drop first)
      exact ⟨after, by rw [← e, ← List.append_assoc, List.take_append_drop]⟩
    · have all : message.take first = message := List.take_of_length_le (by omega)
      rw [all, fill, List.append_assoc]
      exact List.prefix_append _ _
  exact (List.prefix_iff_eq_take.mp whole).symm

/-- A message of 7609 bytes at most needs no more than the 128 numbers that
packets after the first can have. -/
theorem cut_length (rest : Bytes) (count : Nat) (h : rest.length ≤ count * next) :
    (cut rest).length ≤ count := by
  fun_induction cut rest generalizing count with
  | case1 => simp
  | case2 rest some ih =>
    have : 0 < rest.length := List.length_pos_iff.mpr some
    cases count with
    | zero => simp at h; exact absurd h some
    | succ count =>
      have := ih count (by simp only [List.length_drop]; simp only [next] at h ⊢; omega)
      simp only [List.length_cons]; omega

theorem fits (message : Bytes) (h : message.length ≤ 7609) :
    (cut (message.drop first)).length ≤ 128 :=
  cut_length _ _ (by simp only [List.length_drop, first, next]; omega)

end Packets
