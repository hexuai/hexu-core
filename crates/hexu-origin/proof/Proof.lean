module
prelude
public import Expected
import Anneal.MirWp

namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

theorem policy : Spec.transportPolicy Captured.program := by
  intro tls http localHost zero
  have run : execProg (entryProgForBody Captured.program 0) 32
      (Spec.call tls http localHost zero)
      (fun out => out = Spec.result tls http localHost zero) := by
    cases tls <;> cases http <;> cases localHost <;> cases zero <;> rfl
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
    change checkArgsMatch args [.bool, .bool, .bool, .bool] = true at valid
    let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
    let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
    let ⟨_, _, e3, a3, r3⟩ := checkArgsMatch_cons_iff.mp r2
    let ⟨_, _, e4, a4, r4⟩ := checkArgsMatch_cons_iff.mp r3
    let ⟨tls, h1⟩ := checkVal_bool_iff.mp a1
    let ⟨http, h2⟩ := checkVal_bool_iff.mp a2
    let ⟨localHost, h3⟩ := checkVal_bool_iff.mp a3
    let ⟨zero, h4⟩ := checkVal_bool_iff.mp a4
    rw [e1, e2, e3, e4, h1, h2, h3, h4, checkArgsMatch_nil_iff.mp r4]
    exact (policy tls http localHost zero).1.1
end Proof
