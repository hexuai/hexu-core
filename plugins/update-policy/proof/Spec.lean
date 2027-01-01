module
prelude
public import Trusted.MirSemantics

@[expose] public section
namespace Spec
open Trusted.MirAst Trusted.MirSemantics

-- Only an ordinary interactive launch can run the background updater.
def eligible : Bool → Bool → Bool
  | false, false => true
  | _, _ => false

def call (bench scripted : Bool) : Query :=
  { args := [.bool bench, .bool scripted] }

def result (bench scripted : Bool) : TerminalOut :=
  .returned ⟨.bool (eligible bench scripted), ⟨[]⟩⟩

noncomputable def updatePolicy (p : Program) : Prop :=
  ∀ bench scripted : Bool,
    let entry := entryProgForBody p 0
    let q := call bench scripted
    let expected := result bench scripted
    SatisfiesPost entry q (fun out => out = expected) ∧
      (¬ Diverges entry q) ∧ Behavior entry q expected

noncomputable def specs : Specs := ⟨fun _ _ => True, updatePolicy⟩
end Spec
end
