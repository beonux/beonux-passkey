-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

import Std.Data.String.ToNat

/-! A model of `src/list`: what `find`, `add` and `remove` do to the passkeys
of a person, and that no person reaches the list of another. -/

namespace Passkeys

structure Passkey where
  id : Nat
  website : String
  account : Nat
  discoverable : Bool
deriving DecidableEq

abbrev Listed := List Passkey

def offered (website : String) (allow : List Nat) (p : Passkey) : Bool :=
  p.website == website && (allow.contains p.id || (allow.isEmpty && p.discoverable))

def find (list : Listed) (website : String) (allow : List Nat) : Listed :=
  list.reverse.filter (offered website allow)

def replaces (new old : Passkey) : Bool :=
  new.website == old.website && new.account == old.account && new.discoverable && old.discoverable

/-- `add` when there is room. -/
def add (list : Listed) (new : Passkey) : Listed := list.eraseP (replaces new) ++ [new]

def remove (list : Listed) (id : Nat) : Listed := list.filter (·.id != id)

/-- What a website finds was made for it and is in the list. -/
theorem find_own {list : Listed} {website : String} {allow : List Nat} {p : Passkey}
    (h : p ∈ find list website allow) : p ∈ list ∧ p.website = website := by
  simp only [find, offered, List.mem_filter, List.mem_reverse, Bool.and_eq_true, beq_iff_eq] at h
  exact ⟨h.1, h.2.1⟩

/-- When the website names passkeys, it gets no other. -/
theorem find_named {list : Listed} {website : String} {allow : List Nat} {p : Passkey}
    (some : allow ≠ []) (h : p ∈ find list website allow) : p.id ∈ allow := by
  simp only [find, offered, List.mem_filter, Bool.and_eq_true, Bool.or_eq_true,
    List.contains_iff_mem, List.isEmpty_iff] at h
  exact h.2.2.resolve_right fun e => some e.1

/-- The new passkey is there. -/
theorem add_mem (list : Listed) (new : Passkey) : new ∈ add list new := by simp [add]

/-- Adding a passkey for one website or account loses none of any other. -/
theorem add_keeps {list : Listed} {new p : Passkey} (h : p ∈ list) (other : replaces new p = false) :
    p ∈ add list new := by
  simp only [add, List.mem_append]
  exact Or.inl ((List.mem_eraseP_of_neg (by simp [other])).mpr h)

/-- One passkey goes at most. -/
theorem add_length (list : Listed) (new : Passkey) : list.length ≤ (add list new).length := by
  have := List.length_eraseP (p := replaces new) (l := list)
  simp only [add, List.length_append, List.length_singleton]
  split at this <;> omega

/-- Removing takes away that one and no other. -/
theorem mem_remove {list : Listed} {id : Nat} {p : Passkey} :
    p ∈ remove list id ↔ p ∈ list ∧ p.id ≠ id := by simp [remove]

/-- The folder: a list for each person, by the name of the file. -/
def Folder := String → Listed

def file (owner : Nat) : String := toString owner ++ ".list"

def write (folder : Folder) (owner : Nat) (list : Listed) : Folder :=
  fun name => if name = file owner then list else folder name

/-- Two people never share a file. -/
theorem file_own {a b : Nat} (h : file a = file b) : a = b := by
  have h : toString a = toString b := (String.append_left_inj _).mp h
  exact Nat.repr_inj.mp h

/-- Writing the list of one person changes that of nobody else. -/
theorem write_other (folder : Folder) {owner other : Nat} (h : other ≠ owner) (list : Listed) :
    write folder owner list (file other) = folder (file other) := by
  have : file other ≠ file owner := fun e => h (file_own e)
  simp [write, this]

end Passkeys
