module
prelude
public import Trusted.MirSemantics

@[expose] public section
namespace Spec
open Trusted.MirAst Trusted.MirSemantics

-- Port zero is never usable. HTTPS works anywhere. Plain HTTP requires loopback.
def allowed : Bool → Bool → Bool → Bool → Bool
  | _, _, _, true => false
  | true, _, _, false => true
  | false, true, true, false => true
  | _, _, _, _ => false

def call (tls http localHost zero : Bool) : Query :=
  { args := [.bool tls, .bool http, .bool localHost, .bool zero] }

def result (tls http localHost zero : Bool) : TerminalOut :=
  .returned ⟨.bool (allowed tls http localHost zero), ⟨[]⟩⟩

noncomputable def transportPolicy (p : Program) : Prop :=
  ∀ tls http localHost zero : Bool,
    let entry := entryProgForBody p 0
    let q := call tls http localHost zero
    let expected := result tls http localHost zero
    SatisfiesPost entry q (fun out => out = expected) ∧
      (¬ Diverges entry q) ∧ Behavior entry q expected

noncomputable def specs : Specs := ⟨fun _ _ => True, transportPolicy⟩
end Spec
end
