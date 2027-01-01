module
prelude
public import Expected
import Anneal.MirWp

namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

theorem policy : Spec.updatePolicy Captured.program := by
  intro bench scripted
  have run : execProg (entryProgForBody Captured.program 0) 32
      (Spec.call bench scripted)
      (fun out => out = Spec.result bench scripted) := by
    cases bench <;> cases scripted <;> rfl
  have ⟨post, terminates, _, returned, result⟩ :=
    wellFormed_and_spec_of_wp _ _ 32 _ (wpProg_of_execProg run)
  exact ⟨post, terminates, result ▸ returned⟩

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, policy⟩
  intro id body found
  cases id with
  | succ _ => cases found
  | zero =>
    have same : Captured.program.bodies[0] = body := Option.some.inj found
    subst body
    refine ⟨found, rfl, ?_⟩
    intro args valid _
    change checkArgsMatch args [.bool, .bool] = true at valid
    let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
    let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
    let ⟨bench, h1⟩ := checkVal_bool_iff.mp a1
    let ⟨scripted, h2⟩ := checkVal_bool_iff.mp a2
    rw [e1, e2, h1, h2, checkArgsMatch_nil_iff.mp r2]
    exact (policy bench scripted).1.1
end Proof
