module
prelude
public import Expected
import Anneal.MirWp
import Init.ByCases
import Init.Data.Int.Order
import Init.Omega

namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.Framework.StepWp

set_option maxHeartbeats 1500000
set_option linter.unusedSimpArgs false

private theorem u64Valid (bits : BitVec 128) (fits : truncateBits .i64 bits = bits) :
    checkVal (Spec.u64Val bits) (.int .i64 false) = true :=
  checkVal_int_iff.mpr ⟨bits, rfl, fits⟩

private theorem boolValid (value : Bool) : checkVal (.bool value) .bool = true := by
  cases value <;> rfl

private theorem u64Const0Valid :
    checkVal (.scalar ⟨.i64, false, BitVec.ofNat 128 0⟩) (.int .i64 false) = true := rfl

private theorem ofNat128_toNat_eq {n : Nat} (h : n < 2 ^ 128) :
    (BitVec.ofNat 128 n).toNat = n :=
  Nat.mod_eq_of_lt h

private theorem u64_toNat_lt (bits : BitVec 128) (fits : truncateBits .i64 bits = bits) :
    bits.toNat < 18446744073709551616 := by
  rw [← fits, toNat_truncateBits]
  exact Nat.mod_lt bits.toNat (by decide)

private theorem u64_ofNat_fits {n : Nat} (h : n < 18446744073709551616) :
    truncateBits .i64 (BitVec.ofNat 128 n) = BitVec.ofNat 128 n := by
  apply truncateBits_of_toNat_lt
  rw [ofNat128_toNat_eq (Nat.lt_trans h (by decide))]
  exact h

private theorem evalBinOp_u64_gt (a b : BitVec 128)
    (aFits : truncateBits .i64 a = a) (bFits : truncateBits .i64 b = b) :
    evalBinOp .gt (Spec.u64Val a) (Spec.u64Val b) =
      .ok (.bool (decide (b.toNat < a.toNat))) := by
  have ha : a.toNat < intWidthModulus .i64 := u64_toNat_lt a aFits
  have hb : b.toNat < intWidthModulus .i64 := u64_toNat_lt b bFits
  rw [Spec.u64Val, Spec.u64Val, (evalBinOp_cmp_eq .i64 false a b).2.2.2.2.1,
      decodeScalar_unsigned_of_lt ha, decodeScalar_unsigned_of_lt hb]
  congr 2
  by_cases h : b.toNat < a.toNat
  · rw [decide_eq_true h]
    exact decide_eq_true (Int.ofNat_lt.mpr h)
  · rw [decide_eq_false h]
    exact decide_eq_false (fun h' => h (Int.ofNat_lt.mp h'))

private theorem evalBinOp_u64_ge (a b : BitVec 128)
    (aFits : truncateBits .i64 a = a) (bFits : truncateBits .i64 b = b) :
    evalBinOp .ge (Spec.u64Val a) (Spec.u64Val b) =
      .ok (.bool (decide (b.toNat ≤ a.toNat))) := by
  have ha : a.toNat < intWidthModulus .i64 := u64_toNat_lt a aFits
  have hb : b.toNat < intWidthModulus .i64 := u64_toNat_lt b bFits
  rw [Spec.u64Val, Spec.u64Val, (evalBinOp_cmp_eq .i64 false a b).2.2.2.2.2,
      decodeScalar_unsigned_of_lt ha, decodeScalar_unsigned_of_lt hb]
  congr 2
  by_cases h : b.toNat ≤ a.toNat
  · rw [decide_eq_true h]
    exact decide_eq_true (Int.ofNat_le.mpr h)
  · rw [decide_eq_false h]
    exact decide_eq_false (fun h' => h (Int.ofNat_le.mp h'))

private theorem returns_of_exec {p : Program} {id : DefId} {q : Query} {val : Val} {fuel : Nat}
    (run : execProg (entryProgForBody p id) fuel q (fun out => out = Spec.outcome val)) :
    Spec.returns p id q val := by
  have ⟨post, terminates, _, returned, result⟩ :=
    wellFormed_and_spec_of_wp _ _ fuel _ (wpProg_of_execProg run)
  exact ⟨post, terminates, result ▸ returned⟩

private theorem tokenBudgetReachedCorrect (limit used : BitVec 128) (hasUsage : Bool)
    (limitFits : truncateBits .i64 limit = limit) (usedFits : truncateBits .i64 used = used) :
    Spec.returns Captured.program 0 (Spec.tokenBudgetQuery limit hasUsage used)
      (Spec.tokenBudgetResult limit hasUsage used) := by
  have valid : ValidEntryArgs Captured.body_0 [Spec.u64Val limit, .bool hasUsage, Spec.u64Val used] := by
    change checkArgsMatch [Spec.u64Val limit, .bool hasUsage, Spec.u64Val used]
      [.int .i64 false, .bool, .int .i64 false] = true
    simp only [checkArgsMatch, u64Valid limit limitFits, boolValid hasUsage,
      u64Valid used usedFits, Bool.and_self]
  have h0Fits : truncateBits .i64 (BitVec.ofNat 128 0) = BitVec.ofNat 128 0 :=
    u64_ofNat_fits (by decide)
  have hGt0 : evalBinOp .gt (Spec.u64Val limit) (.scalar ⟨.i64, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (decide (0 < limit.toNat))) := by
    have h := evalBinOp_u64_gt limit (BitVec.ofNat 128 0) limitFits h0Fits
    rw [ofNat128_toNat_eq (by decide)] at h
    exact h
  have hGe := evalBinOp_u64_ge used limit usedFits limitFits
  have run : execProg (entryProgForBody Captured.program 0) 64
      (Spec.tokenBudgetQuery limit hasUsage used)
      (fun out => out = Spec.outcome (Spec.tokenBudgetResult limit hasUsage used)) := by
    unfold Spec.tokenBudgetQuery execProg
    rw [initState_entryProgForBody (body := Captured.body_0) rfl rfl valid]
    change execState (entryProgForBody Captured.program 0) 64
      (mkState 0 0 [.immediate none, .immediate (some (Spec.u64Val limit)),
        .immediate (some (.bool hasUsage)), .immediate (some (Spec.u64Val used)),
        .dead, .dead, .dead, .dead, .dead]) _
    by_cases hPos : 0 < limit.toNat
    · have gtFlag : evalBinOp .gt (Spec.u64Val limit) (.scalar ⟨.i64, false, BitVec.ofNat 128 0⟩) =
          .ok (.bool true) := by
        simpa [decide_eq_true hPos] using hGt0
      cases hasUsage with
      | false =>
        have hRes : Spec.tokenBudgetBool limit.toNat false used.toNat = false := by
          unfold Spec.tokenBudgetBool
          exact decide_eq_false (by intro h; cases h.2.1)
        simp only [execOutcomeState, execStepOutcome]
        repeat
          rw [execStepPred_succ_iff]
          simp (config := { ground := true }) only [
            evalStep, activeFrameBody, entryProgForBody, Captured.program, Captured.body_0,
            Trusted.MirSemantics.getElem?, mkState, evalStatement, liveUninitSlot,
            deallocateLocal, evalRvalue, evalPrimitiveOperand, evalOperandToSlot, evalConstLit,
            isPrimitiveReadableTy, writePlace,
            u64Valid limit limitFits, u64Valid used usedFits, u64Const0Valid, boolValid,
            Trusted.MirSemantics.setElem?, attachCallers, Nat.beq, List.length, evalTerminator,
            evalBoolSwitchBranches, jumpToBlock, gtFlag,
            decide_true, decide_false, ite_true, ite_false, Bool.not_true, Bool.not_false,
            reduceCtorEq]
        simp [Spec.outcome, Spec.tokenBudgetResult, hRes]
      | true =>
        by_cases hReached : limit.toNat ≤ used.toNat
        · have geFlag : evalBinOp .ge (Spec.u64Val used) (Spec.u64Val limit) =
              .ok (.bool true) := by
            simpa [decide_eq_true hReached] using hGe
          have hRes : Spec.tokenBudgetBool limit.toNat true used.toNat = true := by
            unfold Spec.tokenBudgetBool
            exact decide_eq_true ⟨hPos, rfl, hReached⟩
          simp only [execOutcomeState, execStepOutcome]
          repeat
            rw [execStepPred_succ_iff]
            simp (config := { ground := true }) only [
              evalStep, activeFrameBody, entryProgForBody, Captured.program, Captured.body_0,
              Trusted.MirSemantics.getElem?, mkState, evalStatement, liveUninitSlot,
              deallocateLocal, evalRvalue, evalPrimitiveOperand, evalOperandToSlot, evalConstLit,
              isPrimitiveReadableTy, writePlace,
              u64Valid limit limitFits, u64Valid used usedFits, u64Const0Valid, boolValid,
              Trusted.MirSemantics.setElem?, attachCallers, Nat.beq, List.length, evalTerminator,
              evalBoolSwitchBranches, jumpToBlock, gtFlag, geFlag,
              decide_true, decide_false, ite_true, ite_false, Bool.not_true, Bool.not_false,
              reduceCtorEq]
          simp [Spec.outcome, Spec.tokenBudgetResult, hRes]
        · have geFlag : evalBinOp .ge (Spec.u64Val used) (Spec.u64Val limit) =
              .ok (.bool false) := by
            simpa [decide_eq_false hReached] using hGe
          have hRes : Spec.tokenBudgetBool limit.toNat true used.toNat = false := by
            unfold Spec.tokenBudgetBool
            exact decide_eq_false (fun h => hReached h.2.2)
          simp only [execOutcomeState, execStepOutcome]
          repeat
            rw [execStepPred_succ_iff]
            simp (config := { ground := true }) only [
              evalStep, activeFrameBody, entryProgForBody, Captured.program, Captured.body_0,
              Trusted.MirSemantics.getElem?, mkState, evalStatement, liveUninitSlot,
              deallocateLocal, evalRvalue, evalPrimitiveOperand, evalOperandToSlot, evalConstLit,
              isPrimitiveReadableTy, writePlace,
              u64Valid limit limitFits, u64Valid used usedFits, u64Const0Valid, boolValid,
              Trusted.MirSemantics.setElem?, attachCallers, Nat.beq, List.length, evalTerminator,
              evalBoolSwitchBranches, jumpToBlock, gtFlag, geFlag,
              decide_true, decide_false, ite_true, ite_false, Bool.not_true, Bool.not_false,
              reduceCtorEq]
          simp [Spec.outcome, Spec.tokenBudgetResult, hRes]
    · have gtFlag : evalBinOp .gt (Spec.u64Val limit) (.scalar ⟨.i64, false, BitVec.ofNat 128 0⟩) =
          .ok (.bool false) := by
        simpa [decide_eq_false hPos] using hGt0
      have hRes : Spec.tokenBudgetBool limit.toNat hasUsage used.toNat = false := by
        unfold Spec.tokenBudgetBool
        exact decide_eq_false (fun h => hPos h.1)
      simp only [execOutcomeState, execStepOutcome]
      repeat
        rw [execStepPred_succ_iff]
        simp (config := { ground := true }) only [
          evalStep, activeFrameBody, entryProgForBody, Captured.program, Captured.body_0,
          Trusted.MirSemantics.getElem?, mkState, evalStatement, liveUninitSlot,
          deallocateLocal, evalRvalue, evalPrimitiveOperand, evalOperandToSlot, evalConstLit,
          isPrimitiveReadableTy, writePlace,
          u64Valid limit limitFits, u64Valid used usedFits, u64Const0Valid, boolValid,
          Trusted.MirSemantics.setElem?, attachCallers, Nat.beq, List.length, evalTerminator,
          evalBoolSwitchBranches, jumpToBlock, gtFlag,
          decide_true, decide_false, ite_true, ite_false, Bool.not_true, Bool.not_false,
          reduceCtorEq]
      simp [Spec.outcome, Spec.tokenBudgetResult, hRes]
  exact returns_of_exec run

private theorem anyReachedCorrect (tokens usd : Bool) :
    Spec.returns Captured.program 1 (Spec.twoBoolQuery tokens usd)
      (.bool (Spec.anyReachedBool tokens usd)) := by
  have run : execProg (entryProgForBody Captured.program 1) 32
      (Spec.twoBoolQuery tokens usd)
      (fun out => out = Spec.outcome (.bool (Spec.anyReachedBool tokens usd))) := by
    cases tokens <;> cases usd <;> rfl
  exact returns_of_exec run

private theorem newlyReachedCorrect (prevTokens prevUsd nextTokens nextUsd : Bool) :
    Spec.returns Captured.program 2 (Spec.fourBoolQuery prevTokens prevUsd nextTokens nextUsd)
      (.bool (Spec.newlyReachedBool prevTokens prevUsd nextTokens nextUsd)) := by
  have run : execProg (entryProgForBody Captured.program 2) 64
      (Spec.fourBoolQuery prevTokens prevUsd nextTokens nextUsd)
      (fun out => out = Spec.outcome (.bool (Spec.newlyReachedBool prevTokens prevUsd nextTokens nextUsd))) := by
    cases prevTokens <;> cases prevUsd <;> cases nextTokens <;> cases nextUsd <;> rfl
  exact returns_of_exec run

private theorem reachedLabelCodeCorrect (tokens usd : Bool) :
    Spec.returns Captured.program 3 (Spec.twoBoolQuery tokens usd)
      (Spec.u8Val (Spec.labelCodeNat tokens usd)) := by
  have run : execProg (entryProgForBody Captured.program 3) 32
      (Spec.twoBoolQuery tokens usd)
      (fun out => out = Spec.outcome (Spec.u8Val (Spec.labelCodeNat tokens usd))) := by
    cases tokens <;> cases usd <;> rfl
  exact returns_of_exec run

private theorem observeShouldClearCorrect (nextTokens nextUsd : Bool) :
    Spec.returns Captured.program 4 (Spec.twoBoolQuery nextTokens nextUsd)
      (.bool (Spec.observeClearBool nextTokens nextUsd)) := by
  have run : execProg (entryProgForBody Captured.program 4) 32
      (Spec.twoBoolQuery nextTokens nextUsd)
      (fun out => out = Spec.outcome (.bool (Spec.observeClearBool nextTokens nextUsd))) := by
    cases nextTokens <;> cases nextUsd <;> rfl
  exact returns_of_exec run

private theorem observeNotifyCodeCorrect (prevTokens prevUsd nextTokens nextUsd : Bool) :
    Spec.returns Captured.program 5 (Spec.fourBoolQuery prevTokens prevUsd nextTokens nextUsd)
      (Spec.u8Val (Spec.observeNotifyCodeNat prevTokens prevUsd nextTokens nextUsd)) := by
  have run : execProg (entryProgForBody Captured.program 5) 64
      (Spec.fourBoolQuery prevTokens prevUsd nextTokens nextUsd)
      (fun out => out = Spec.outcome (Spec.u8Val (Spec.observeNotifyCodeNat prevTokens prevUsd nextTokens nextUsd))) := by
    cases prevTokens <;> cases prevUsd <;> cases nextTokens <;> cases nextUsd <;> rfl
  exact returns_of_exec run

private theorem observeCancelCorrect (prevCancel nextTokens nextUsd stopRunning isRunning : Bool) :
    Spec.returns Captured.program 6
      (Spec.fiveBoolQuery prevCancel nextTokens nextUsd stopRunning isRunning)
      (.bool (Spec.observeCancelBool prevCancel nextTokens nextUsd stopRunning isRunning)) := by
  have run : execProg (entryProgForBody Captured.program 6) 64
      (Spec.fiveBoolQuery prevCancel nextTokens nextUsd stopRunning isRunning)
      (fun out => out = Spec.outcome (.bool (Spec.observeCancelBool prevCancel nextTokens nextUsd stopRunning isRunning))) := by
    cases prevCancel <;> cases nextTokens <;> cases nextUsd <;> cases stopRunning <;> cases isRunning <;> rfl
  exact returns_of_exec run

private theorem observeCancelRequestedCorrect (nextTokens nextUsd stopRunning isRunning : Bool) :
    Spec.returns Captured.program 7
      (Spec.fourBoolQuery nextTokens nextUsd stopRunning isRunning)
      (.bool (Spec.observeCancelRequestedBool nextTokens nextUsd stopRunning isRunning)) := by
  have run : execProg (entryProgForBody Captured.program 7) 64
      (Spec.fourBoolQuery nextTokens nextUsd stopRunning isRunning)
      (fun out => out = Spec.outcome (.bool (Spec.observeCancelRequestedBool nextTokens nextUsd stopRunning isRunning))) := by
    cases nextTokens <;> cases nextUsd <;> cases stopRunning <;> cases isRunning <;> rfl
  exact returns_of_exec run

private theorem transitionInvariantsCorrect :
    Spec.transitionInvariantsPolicy Captured.program := by
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · intro used hasUsage usedFits
    have h0Fits : truncateBits .i64 (BitVec.ofNat 128 0) = BitVec.ofNat 128 0 :=
      u64_ofNat_fits (by decide)
    have h := tokenBudgetReachedCorrect (BitVec.ofNat 128 0) used hasUsage h0Fits usedFits
    have hRes : Spec.tokenBudgetResult (BitVec.ofNat 128 0) hasUsage used = .bool false := by
      unfold Spec.tokenBudgetResult Spec.tokenBudgetBool
      rw [ofNat128_toNat_eq (by decide)]
      have hf : decide (0 < 0 ∧ hasUsage = true ∧ 0 ≤ used.toNat) = false :=
        decide_eq_false (fun hc => Nat.lt_irrefl 0 hc.1)
      rw [hf]
    simpa [hRes] using h
  · intro limit used limitFits usedFits
    have h := tokenBudgetReachedCorrect limit used false limitFits usedFits
    have hRes : Spec.tokenBudgetResult limit false used = .bool false := by
      unfold Spec.tokenBudgetResult Spec.tokenBudgetBool
      have hf : decide (0 < limit.toNat ∧ false = true ∧ limit.toNat ≤ used.toNat) = false :=
        decide_eq_false (by intro hc; cases hc.2.1)
      rw [hf]
    simpa [hRes] using h
  · intro prevTokens prevUsd prevCancel stopRunning isRunning
    refine ⟨?_, ?_, ?_, ?_⟩
    · exact observeShouldClearCorrect false false
    · have h := observeNotifyCodeCorrect prevTokens prevUsd false false
      have hEq : Spec.observeNotifyCodeNat prevTokens prevUsd false false = Spec.labelNone := by
        cases prevTokens <;> cases prevUsd <;> rfl
      simpa [hEq] using h
    · have h := observeCancelCorrect prevCancel false false stopRunning isRunning
      have hEq : Spec.observeCancelBool prevCancel false false stopRunning isRunning = false := by
        cases prevCancel <;> cases stopRunning <;> cases isRunning <;> rfl
      simpa [hEq] using h
    · have h := observeCancelRequestedCorrect false false stopRunning isRunning
      have hEq : Spec.observeCancelRequestedBool false false stopRunning isRunning = false := by
        cases stopRunning <;> cases isRunning <;> rfl
      simpa [hEq] using h
  · intro nextTokens nextUsd stopRunning isRunning
    have h := observeCancelCorrect true nextTokens nextUsd stopRunning isRunning
    have hEq : Spec.observeCancelBool true nextTokens nextUsd stopRunning isRunning = false := by
      cases nextTokens <;> cases nextUsd <;> cases stopRunning <;> cases isRunning <;> rfl
    simpa [hEq] using h
  · intro prevTokens prevUsd
    have h := observeNotifyCodeCorrect prevTokens prevUsd prevTokens prevUsd
    have hEq : Spec.observeNotifyCodeNat prevTokens prevUsd prevTokens prevUsd = Spec.labelNone := by
      cases prevTokens <;> cases prevUsd <;> rfl
    simpa [hEq] using h

private theorem tokenBudgetReachedVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 0 = some body) :
    BodyVerified Captured.program 0 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_0 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.int .i64 false, .bool, .int .i64 false] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨_, _, e3, a3, r3⟩ := checkArgsMatch_cons_iff.mp r2
  let ⟨limit, h1, limitFits⟩ := checkVal_int_iff.mp a1
  let ⟨hasUsage, h2⟩ := checkVal_bool_iff.mp a2
  let ⟨used, h3, usedFits⟩ := checkVal_int_iff.mp a3
  rw [e1, e2, e3, h1, h2, h3, checkArgsMatch_nil_iff.mp r3]
  exact (tokenBudgetReachedCorrect limit used hasUsage limitFits usedFits).1.1

private theorem anyReachedVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 1 = some body) :
    BodyVerified Captured.program 1 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_1 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨tokens, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨usd, h2⟩ := checkVal_bool_iff.mp a2
  rw [e1, e2, h1, h2, checkArgsMatch_nil_iff.mp r2]
  exact (anyReachedCorrect tokens usd).1.1

private theorem newlyReachedVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 2 = some body) :
    BodyVerified Captured.program 2 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_2 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool, .bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨_, _, e3, a3, r3⟩ := checkArgsMatch_cons_iff.mp r2
  let ⟨_, _, e4, a4, r4⟩ := checkArgsMatch_cons_iff.mp r3
  let ⟨pt, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨pu, h2⟩ := checkVal_bool_iff.mp a2
  let ⟨nt, h3⟩ := checkVal_bool_iff.mp a3
  let ⟨nu, h4⟩ := checkVal_bool_iff.mp a4
  rw [e1, e2, e3, e4, h1, h2, h3, h4, checkArgsMatch_nil_iff.mp r4]
  exact (newlyReachedCorrect pt pu nt nu).1.1

private theorem reachedLabelCodeVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 3 = some body) :
    BodyVerified Captured.program 3 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_3 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨tokens, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨usd, h2⟩ := checkVal_bool_iff.mp a2
  rw [e1, e2, h1, h2, checkArgsMatch_nil_iff.mp r2]
  exact (reachedLabelCodeCorrect tokens usd).1.1

private theorem observeShouldClearVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 4 = some body) :
    BodyVerified Captured.program 4 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_4 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨nt, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨nu, h2⟩ := checkVal_bool_iff.mp a2
  rw [e1, e2, h1, h2, checkArgsMatch_nil_iff.mp r2]
  exact (observeShouldClearCorrect nt nu).1.1

private theorem observeNotifyCodeVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 5 = some body) :
    BodyVerified Captured.program 5 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_5 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool, .bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨_, _, e3, a3, r3⟩ := checkArgsMatch_cons_iff.mp r2
  let ⟨_, _, e4, a4, r4⟩ := checkArgsMatch_cons_iff.mp r3
  let ⟨pt, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨pu, h2⟩ := checkVal_bool_iff.mp a2
  let ⟨nt, h3⟩ := checkVal_bool_iff.mp a3
  let ⟨nu, h4⟩ := checkVal_bool_iff.mp a4
  rw [e1, e2, e3, e4, h1, h2, h3, h4, checkArgsMatch_nil_iff.mp r4]
  exact (observeNotifyCodeCorrect pt pu nt nu).1.1

private theorem observeCancelVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 6 = some body) :
    BodyVerified Captured.program 6 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_6 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool, .bool, .bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨_, _, e3, a3, r3⟩ := checkArgsMatch_cons_iff.mp r2
  let ⟨_, _, e4, a4, r4⟩ := checkArgsMatch_cons_iff.mp r3
  let ⟨_, _, e5, a5, r5⟩ := checkArgsMatch_cons_iff.mp r4
  let ⟨pc, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨nt, h2⟩ := checkVal_bool_iff.mp a2
  let ⟨nu, h3⟩ := checkVal_bool_iff.mp a3
  let ⟨sr, h4⟩ := checkVal_bool_iff.mp a4
  let ⟨ir, h5⟩ := checkVal_bool_iff.mp a5
  rw [e1, e2, e3, e4, e5, h1, h2, h3, h4, h5, checkArgsMatch_nil_iff.mp r5]
  exact (observeCancelCorrect pc nt nu sr ir).1.1

private theorem observeCancelRequestedVerified (body : Body)
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies 7 = some body) :
    BodyVerified Captured.program 7 body (Spec.specs.safety body.identity) := by
  have same : Captured.body_7 = body := Option.some.inj found
  subst body
  refine ⟨found, rfl, ?_⟩
  intro args valid _
  change checkArgsMatch args [.bool, .bool, .bool, .bool] = true at valid
  let ⟨_, _, e1, a1, r1⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨_, _, e2, a2, r2⟩ := checkArgsMatch_cons_iff.mp r1
  let ⟨_, _, e3, a3, r3⟩ := checkArgsMatch_cons_iff.mp r2
  let ⟨_, _, e4, a4, r4⟩ := checkArgsMatch_cons_iff.mp r3
  let ⟨nt, h1⟩ := checkVal_bool_iff.mp a1
  let ⟨nu, h2⟩ := checkVal_bool_iff.mp a2
  let ⟨sr, h3⟩ := checkVal_bool_iff.mp a3
  let ⟨ir, h4⟩ := checkVal_bool_iff.mp a4
  rw [e1, e2, e3, e4, h1, h2, h3, h4, checkArgsMatch_nil_iff.mp r4]
  exact (observeCancelRequestedCorrect nt nu sr ir).1.1

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_,
    tokenBudgetReachedCorrect,
    anyReachedCorrect,
    newlyReachedCorrect,
    reachedLabelCodeCorrect,
    observeShouldClearCorrect,
    observeNotifyCodeCorrect,
    observeCancelCorrect,
    observeCancelRequestedCorrect,
    transitionInvariantsCorrect⟩
  intro id body found
  cases id with
  | zero => exact tokenBudgetReachedVerified body found
  | succ rest =>
    cases rest with
    | zero => exact anyReachedVerified body found
    | succ rest =>
      cases rest with
      | zero => exact newlyReachedVerified body found
      | succ rest =>
        cases rest with
        | zero => exact reachedLabelCodeVerified body found
        | succ rest =>
          cases rest with
          | zero => exact observeShouldClearVerified body found
          | succ rest =>
            cases rest with
            | zero => exact observeNotifyCodeVerified body found
            | succ rest =>
              cases rest with
              | zero => exact observeCancelVerified body found
              | succ rest =>
                cases rest with
                | zero => exact observeCancelRequestedVerified body found
                | succ _ => cases found
end Proof
