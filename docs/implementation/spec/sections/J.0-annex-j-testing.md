## Annex J — Testing

> **In brief** — *Concept:* how the invariants are proved: the invariant list, the fixture corpus, fuzzing and conformance tests · *Basis:* the verification log's format work; the adapter contract of §7.3 · *Stance:* every adapter has fixtures; every invariant has a test that would notice its violation · *Implementation:* a fixture corpus per format, differential fuzzing against the real tool, conformance for the language · *Edges:* not yet reviewed

The write path is tested as a set of invariants over properties, because example-based tests will
not find the case where a comment shifts by one byte. Every invariant below is a `proptest`
property over the fixture corpus plus generated mutants.
