### T.11 Errata in v3.5 corrected here

1. §30.5 said "optional LLGuidance or GBNF grammar" and "`mistral.rs` is evaluated as a fallback
   engine": the pair is pinned (D189), GBNF is a fallback only, and `mistral.rs` is rejected.
2. NFR71's "+2.3 ms/token" grammar tax was measured on Homebrew `llama-server` 1.2.0 and does not
   carry to the pinned crate build: GBNF there is +20 ms/token; LLGuidance is +0.7–1.3 ms/token.
3. §32.11's "JSON-schema `pattern` is not enforced by llama.cpp 1.2.0" is true of GBNF; LLGuidance
   enforces `pattern` 15/15 and `maxLength 7000`.
4. D188's broad build (`sampler`, `openmp`, `dynamic-backends`) is superseded: `sampler` is an
   empty feature, `openmp` is inert on macOS, `dynamic-backends` does not build (D189, D190).
5. §32.8's dataset list ("Arch or Alpine") is superseded: eight host families, Alpine a container
   extension (D187); nine snapshots, 9,506 program records.
6. 2-R35's "prefill 60 % of the turn" is the unsynchronised Metal split; synced it is 75 %, and
   with state reuse the prefill is 0.09 s of a 1.51 s turn.
7. The Contents list and annexes opener listed annexes to P only; Q, R and S are added, with T.
8. §32.4's field groups are the summary; the field-level record is the protocol-23 card (D192).
9. D187 and D188 were in v3.5 but absent from `requirements-register.md`; both rows are added
   with D189–D196. Both live in Annex R's body, not in the Annex E table, which is why Annex E
   runs D186 → D189.
