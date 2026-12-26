# Finite Latin-square trade study

The independent native study works over complete abstract Latin squares of order 1–8 and minimal balanced two-row or two-column trades. It does not apply Sudoku boxes, real puzzle corpora, or the production solver. Each minimal subset is one cycle of a row-pair permutation; swapping its entries preserves Latin validity, and repeating the same move restores the original. Row/column representations of the same intercalate describe one neighboring square.

For order at most four, the bounded breadth-first traversal produces a spanning witness for every discovered member, with exact edge count only when closure is reached. The independent verifier checks literal balanced subsets, previous-parent witnesses, and closure; it does not call the producer traversal. A budget limit reports unknown, never partial proof. The finite order-four study has 576 vertices and 3,456 undirected edges under these particular move rules, not an unbounded connectivity theorem.

Build the standalone source without external Rust crate dependencies:

```sh
rustc --edition=2021 -O study/latin/main.rs -o latin-study
./latin-study inspect 4 0123123023013012
./latin-study component 4 0123123023013012 576 > proof.txt
./latin-study verify 4 0123123023013012 proof.txt
```

A complete detached record is canonical text and includes the root, all vertices, earlier parent references, minimal trades, and undirected edge count. Replay requires the expected root explicitly and rejects altered claims or noncanonical records. Exit code 3 means the vertex budget proved insufficient; no partial proof is written.

Create a deterministic offline archive with `python3 scripts/package-latin-study.py latin-study.tar`. The archive contains the four named study source, entrypoint, instructions and packaging files plus SHA-256 manifest. It requires an installed Rust compiler, but no crate downloads. The integration test verifies the manifest, byte-identical repack, isolated native test execution and actual CLI acceptance.
