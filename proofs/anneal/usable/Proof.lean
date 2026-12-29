-- SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
-- SPDX-License-Identifier: MIT OR Apache-2.0

module
prelude
public import Expected
import Anneal.MirWp
import Anneal.MirSymExec
import Init.Data.BitVec.Bootstrap
import Init.Data.BitVec.Lemmas
import Init.Omega
import Init.SimpLemmas
import Init.Tactics

namespace Proof

open Trusted.MirAst Trusted.MirSemantics
open Anneal.MirWp Anneal.MirTotal Anneal.MirSymExec Spec

/-! ## What the compiled function computes -/

noncomputable def v (id : Nat) : SymScalar := .var id .i32 false
noncomputable def zero : SymScalar := .lit ⟨.i32, false, BitVec.ofNat 128 0⟩
noncomputable def both : SymBool :=
  .bin .bitAnd (.cmp .eq (v 0) (v 1)) (.cmp .eq (v 2) zero)
noncomputable def vars : List SymVal := [.scalar (v 0), .scalar (v 1), .scalar (v 2)]

theorem run :
    symRunSteps Captured.body_0 80 (symEntry Captured.body_0 vars) = .ret (.bool both) := rfl

/-! ## What that is worth -/

theorem toNat_small {n : Nat} (h : n < 4294967296) : (BitVec.ofNat 128 n).toNat = n := by
  rw [BitVec.toNat_ofNat]; exact Nat.mod_eq_of_lt (Nat.lt_trans h (by decide))

theorem fits {n : Nat} (h : n < 4294967296) : checkVal (number n) (.int .i32 false) = true := by
  have := checkVal_scalar_truncateBits .i32 false (BitVec.ofNat 128 n)
  rw [truncateBits_of_toNat_lt (by rw [toNat_small h]; exact h)] at this
  exact this

theorem decode {n : Nat} (h : n < 4294967296) :
    decodeScalar ⟨.i32, false, BitVec.ofNat 128 n⟩ = Int.ofNat n := by
  rw [decodeScalar_unsigned_of_lt (by rw [toNat_small h]; exact h), toNat_small h]

/-- The three numbers, by the place of their argument. -/
noncomputable def envOf (a b c : Nat) : SymEnv := fun id =>
  match id with
  | 0 => number a
  | 1 => number b
  | _ => number c

theorem v_eval {env : SymEnv} {id n : Nat} (at_id : env id = number n) (h : n < 4294967296) :
    (v id).eval env = ⟨.i32, false, BitVec.ofNat 128 n⟩ := by
  have e := symScalar_var_eval (env := env) (id := id) (w := .i32) (s := false)
    (by rw [at_id]; exact fits h)
  rw [at_id] at e
  exact Val.scalar.inj e

theorem eq_eval {env : SymEnv} {x y : SymScalar} {n m : Nat}
    (hx : x.eval env = ⟨.i32, false, BitVec.ofNat 128 n⟩)
    (hy : y.eval env = ⟨.i32, false, BitVec.ofNat 128 m⟩)
    (h : n < 4294967296) (hm : m < 4294967296) :
    (SymBool.cmp .eq x y).eval env = decide (n = m) := by
  rw [SymBool.eval, hx, hy, evalBinOpComp_eq, (evalBinOp_cmp_eq _ _ _ _).1, decode h, decode hm]
  exact decide_eq_decide.mpr Int.ofNat_inj

theorem and_eval {env : SymEnv} (a b : SymBool) :
    (SymBool.bin .bitAnd a b).eval env = (a.eval env && b.eval env) := by
  rw [SymBool.eval, evalBinOpComp_eq]
  cases a.eval env <;> cases b.eval env <;> rfl

/-! ## The claim -/

theorem all : tells Captured.program := by
  refine ⟨0, ⟨_, rfl, by decide⟩, fun a b c ha hb hc => ⟨both.eval (envOf a b c), ?_, ?_⟩⟩
  · have e : vars.map (SymVal.eval (envOf a b c)) = [number a, number b, number c] := by
      dsimp only [vars, List.map, SymVal.eval]
      rw [v_eval (env := envOf a b c) (id := 0) (n := a) rfl ha, v_eval (env := envOf a b c) (id := 1) (n := b) rfl hb, v_eval (env := envOf a b c) (id := 2) (n := c) rfl hc]; rfl
    have ok : ValidEntryArgs Captured.body_0 (vars.map (SymVal.eval (envOf a b c))) := by
      rw [e]
      exact checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits ha,
        checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits hb,
          checkArgsMatch_cons_iff.mpr ⟨_, _, rfl, fits hc, rfl⟩⟩⟩
    have r := (symRunSteps_entry_behavior (p := Captured.program) (defId := 0)
      rfl rfl (envOf a b c) ok run).2.2.1
    rw [e] at r
    exact r
  · rw [both, and_eval, eq_eval (v_eval (env := envOf a b c) (id := 0) (n := a) rfl ha) (v_eval (env := envOf a b c) (id := 1) (n := b) rfl hb) ha hb,
      eq_eval (v_eval (env := envOf a b c) (id := 2) (n := c) rfl hc) (m := 0) rfl hc (by decide)]
    simp only [Bool.and_eq_true, decide_eq_true_eq]

/-! ## No input at all makes it panic or run for ever -/

theorem safe : BodyVerified Captured.program 0 Captured.body_0 (fun _ => True) := by
  refine symRun_bodyVerified rfl rfl (symRunSteps_ret_symRun run) ?_
  intro xs valid _
  obtain ⟨a, _, rfl, ha, r⟩ := checkArgsMatch_cons_iff.mp valid
  obtain ⟨b, _, rfl, hb, r⟩ := checkArgsMatch_cons_iff.mp r
  obtain ⟨c, _, rfl, hc, r⟩ := checkArgsMatch_cons_iff.mp r
  cases checkArgsMatch_nil_iff.mp r
  let env : SymEnv := fun id => match id with | 0 => a | 1 => b | _ => c
  refine ⟨env, ?_⟩
  dsimp only [vars, List.map, SymVal.eval, v]
  rw [symScalar_var_eval (env := env) (id := 0) ha, symScalar_var_eval (env := env) (id := 1) hb,
    symScalar_var_eval (env := env) (id := 2) hc]
  rfl

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, all⟩
  intro id body found
  match id with
  | 0 =>
    have same : Captured.body_0 = body := Option.some.inj found
    subst body
    exact safe
  | _ + 1 => cases found

end Proof
