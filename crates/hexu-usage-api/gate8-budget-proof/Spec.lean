module
prelude
public import Trusted.MirSemantics

@[expose] public section
namespace Spec
open Trusted.MirAst Trusted.MirSemantics

def labelNone : Nat := 0
def labelToken : Nat := 1
def labelCost : Nat := 2
def labelBoth : Nat := 3

def u8Val (n : Nat) : Val := .scalar ⟨.i8, false, BitVec.ofNat 128 n⟩

def u64Val (bits : BitVec 128) : Val := .scalar ⟨.i64, false, bits⟩

def tokenBudgetQuery (limit : BitVec 128) (hasUsage : Bool) (used : BitVec 128) : Query :=
  { args := [u64Val limit, .bool hasUsage, u64Val used] }

def tokenBudgetBool (limit : Nat) (hasUsage : Bool) (used : Nat) : Bool :=
  decide (0 < limit ∧ hasUsage = true ∧ limit ≤ used)

def tokenBudgetResult (limit : BitVec 128) (hasUsage : Bool) (used : BitVec 128) : Val :=
  .bool (tokenBudgetBool limit.toNat hasUsage used.toNat)

def twoBoolQuery (a b : Bool) : Query :=
  { args := [.bool a, .bool b] }

def fourBoolQuery (a b c d : Bool) : Query :=
  { args := [.bool a, .bool b, .bool c, .bool d] }

def fiveBoolQuery (a b c d e : Bool) : Query :=
  { args := [.bool a, .bool b, .bool c, .bool d, .bool e] }

def anyReachedBool (tokens usd : Bool) : Bool :=
  tokens || usd

def newlyReachedBool (prevTokens prevUsd nextTokens nextUsd : Bool) : Bool :=
  (nextTokens && !prevTokens) || (nextUsd && !prevUsd)

def labelCodeNat (tokens usd : Bool) : Nat :=
  match tokens, usd with
  | false, false => labelNone
  | true, false => labelToken
  | false, true => labelCost
  | true, true => labelBoth

def observeClearBool (nextTokens nextUsd : Bool) : Bool :=
  !(nextTokens || nextUsd)

def observeNotifyCodeNat (prevTokens prevUsd nextTokens nextUsd : Bool) : Nat :=
  if newlyReachedBool prevTokens prevUsd nextTokens nextUsd then
    labelCodeNat nextTokens nextUsd
  else
    labelNone

def observeCancelBool (prevCancel nextTokens nextUsd stopRunning isRunning : Bool) : Bool :=
  (nextTokens || nextUsd) && stopRunning && isRunning && !prevCancel

def observeCancelRequestedBool (nextTokens nextUsd stopRunning isRunning : Bool) : Bool :=
  (nextTokens || nextUsd) && stopRunning && isRunning

def outcome (value : Val) : TerminalOut := .returned ⟨value, ⟨[]⟩⟩

noncomputable def returns (p : Program) (id : DefId) (q : Query) (value : Val) : Prop :=
  let entry := entryProgForBody p id
  let expected := outcome value
  SatisfiesPost entry q (fun out => out = expected) ∧
    (¬ Diverges entry q) ∧ Behavior entry q expected

noncomputable def tokenBudgetReachedPolicy (p : Program) : Prop :=
  ∀ limit used : BitVec 128, ∀ hasUsage : Bool,
    truncateBits .i64 limit = limit →
    truncateBits .i64 used = used →
    returns p 0 (tokenBudgetQuery limit hasUsage used) (tokenBudgetResult limit hasUsage used)

noncomputable def anyReachedPolicy (p : Program) : Prop :=
  ∀ tokens usd : Bool,
    returns p 1 (twoBoolQuery tokens usd) (.bool (anyReachedBool tokens usd))

noncomputable def newlyReachedPolicy (p : Program) : Prop :=
  ∀ prevTokens prevUsd nextTokens nextUsd : Bool,
    returns p 2 (fourBoolQuery prevTokens prevUsd nextTokens nextUsd)
      (.bool (newlyReachedBool prevTokens prevUsd nextTokens nextUsd))

noncomputable def reachedLabelCodePolicy (p : Program) : Prop :=
  ∀ tokens usd : Bool,
    returns p 3 (twoBoolQuery tokens usd) (u8Val (labelCodeNat tokens usd))

noncomputable def observeShouldClearPolicy (p : Program) : Prop :=
  ∀ nextTokens nextUsd : Bool,
    returns p 4 (twoBoolQuery nextTokens nextUsd) (.bool (observeClearBool nextTokens nextUsd))

noncomputable def observeNotifyCodePolicy (p : Program) : Prop :=
  ∀ prevTokens prevUsd nextTokens nextUsd : Bool,
    returns p 5 (fourBoolQuery prevTokens prevUsd nextTokens nextUsd)
      (u8Val (observeNotifyCodeNat prevTokens prevUsd nextTokens nextUsd))

noncomputable def observeCancelPolicy (p : Program) : Prop :=
  ∀ prevCancel nextTokens nextUsd stopRunning isRunning : Bool,
    returns p 6 (fiveBoolQuery prevCancel nextTokens nextUsd stopRunning isRunning)
      (.bool (observeCancelBool prevCancel nextTokens nextUsd stopRunning isRunning))

noncomputable def observeCancelRequestedPolicy (p : Program) : Prop :=
  ∀ nextTokens nextUsd stopRunning isRunning : Bool,
    returns p 7 (fourBoolQuery nextTokens nextUsd stopRunning isRunning)
      (.bool (observeCancelRequestedBool nextTokens nextUsd stopRunning isRunning))

-- Structural transition invariants:
-- 1. Zero token limit or missing token usage never reaches the token budget.
-- 2. Cleared transitions emit no notification, no cancellation, and reset cancel_requested.
-- 3. Cancellation is strictly one-shot per running period and always latches cancel_requested.
noncomputable def transitionInvariantsPolicy (p : Program) : Prop :=
  (∀ used : BitVec 128, ∀ hasUsage : Bool,
    truncateBits .i64 used = used →
    returns p 0 (tokenBudgetQuery (BitVec.ofNat 128 0) hasUsage used) (.bool false)) ∧
  (∀ limit used : BitVec 128,
    truncateBits .i64 limit = limit →
    truncateBits .i64 used = used →
    returns p 0 (tokenBudgetQuery limit false used) (.bool false)) ∧
  (∀ prevTokens prevUsd prevCancel stopRunning isRunning : Bool,
    returns p 4 (twoBoolQuery false false) (.bool true) ∧
    returns p 5 (fourBoolQuery prevTokens prevUsd false false) (u8Val labelNone) ∧
    returns p 6 (fiveBoolQuery prevCancel false false stopRunning isRunning) (.bool false) ∧
    returns p 7 (fourBoolQuery false false stopRunning isRunning) (.bool false)) ∧
  (∀ nextTokens nextUsd stopRunning isRunning : Bool,
    returns p 6 (fiveBoolQuery true nextTokens nextUsd stopRunning isRunning) (.bool false)) ∧
  (∀ prevTokens prevUsd : Bool,
    returns p 5 (fourBoolQuery prevTokens prevUsd prevTokens prevUsd) (u8Val labelNone))

noncomputable def specs : Specs :=
  ⟨fun _ _ => True,
   fun p =>
     tokenBudgetReachedPolicy p ∧
     anyReachedPolicy p ∧
     newlyReachedPolicy p ∧
     reachedLabelCodePolicy p ∧
     observeShouldClearPolicy p ∧
     observeNotifyCodePolicy p ∧
     observeCancelPolicy p ∧
     observeCancelRequestedPolicy p ∧
     transitionInvariantsPolicy p⟩
end Spec
end
