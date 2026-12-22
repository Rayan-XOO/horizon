# Chunk send caches

What the server keeps of outgoing chunks, what it was worth, and what changed. Measured on Blacksmith
testboxes (16 vCPU shared VMs, no GPU) with `tools/server_bench.py --servers horizon`, base (main at
`d89cc79506`) against the branch, alternating, 2 rounds each (`tools/chunk_cache_matrix.sh`,
`tools/chunk_cache_summary.py`). Absolute numbers differ between boxes; compare the two rows of one table.

## What is retained

| Representation | Where | Before |
| --- | --- | --- |
| Encoded section (wire bytes, block entities) | `ChunkEncoder::cache`, by section address | kept for every sent section when more than one player is on, until 32 768 entries |
| Column heightmaps | `ChunkEncoder::heights` | same rule |
| Compressed frame of a body of 8 KiB or more | `conn::SharedFrames`, by body hash | **always**, 32 MiB, even for one player |
| Warm-up results of a batch | `Warm`, then the section cache | dropped at the batch's end unless retained |
| Per-worker section cache | `TerrainSections`, 128 entries each (protected terrain only) | unchanged, now counted (`worker_bytes`) |
| Protected terrain bodies | `terrain::Bodies`, 8 MiB | unchanged |
| Queued network buffers | each connection's `out`: a private copy of the (shared) compressed frame | unchanged, measured (`queued_bytes`) |

Only a second recipient, or a resend of an unchanged section, ever reads the first three back. They were
admitted by "more than one player" and evicted by entry count, so players who never share a view paid for the
cache, and entries of unloaded sections stayed until the count was reached.

## What it was worth (instrumented, original policy, `HORIZON_CHUNK_CACHE=legacy`)

4 dispersed exploring players (`--spread 20000`, 60 s window): kept 81 MiB at the end (the report of ~71 MiB:
32 MiB frames, 37 MiB sections, the rest heightmaps). Hit rates: sections 6 %, frames 6 %, heightmaps 51 %.
Most of what was kept was never read (peak 82 MiB). 10 clustered walking players: sections 85 %, frames 85 %,
heightmaps 57 % hit.

CPU is the other half. Compressing a column costs 0.1 ms; encoding a section about 8 µs. Switching a cache
off (`legacy,noframes` and the like, 10 clustered players, 60 s): MSPT 3.09 for all, compression time 0.46 s →
1.71 s of CPU a minute. The caches save a few seconds of CPU a minute for 30 to 50 MiB; the best case is 25
players walking together (10 s saved in 100 s).

Diagnostic baselines (RSS, MB, one run each, MSPT identical to ±0.1 ms in all):

| Policy | 4 dispersed | 10 clustered |
| --- | --- | --- |
| original | 996 | 694 |
| original, no frames | 949 | 662 |
| original, no heightmaps | 972 | 693 |
| original, no sections | 967 | 656 |
| overlap-gated (this change) | 905–922 | 653–677 |
| second-hit admission | 911 | 677 |
| budget 16 MiB | 912 | 659 |
| budget 96 MiB | 909 | 670 |
| gate "any two players" | 939 | 645 |

- **Second-hit admission** costs a second encode of everything shared and keeps no more than the gate does; no better than the gate alone.
- **Per-cache switches** show the frames were the largest single saving (47 MB for one player's worth of dispersed play), sections and heightmaps 25 to 30 MB each.
- **Budget**: at 25 clustered players MSPT rose as the fixed budget fell (24 MiB 4.41 ms, 48 MiB 4.31, 96 MiB 4.19, original 4.05), so the budget now scales with the players that share terrain.

## What changed

- **Admission by overlap zones.** Each tick the hub takes every player's view (centre, reach: the far ring's reach counts, and a player's other-level areas count in that level) and lists where two players' views overlap (`chunk_cache::overlap_zones`). A section or heightmap is kept only for a column inside a zone; a column outside is dropped at its batch's end (`ChunkEncoder::clear_batch_wire`).
- **Frames kept only for shared bodies.** A body is `Body::Shared` when several batches take it or its column is in a zone; only those go through the compressed-frame cache. A body for one connection is compressed on its own: nothing hashed, nothing kept.
- **One byte budget** for sections, heightmaps and frames together: 32 MiB plus 8 MiB per player whose view overlaps another's (up to 256 MiB), enforced oldest-read first.
- **Aging.** Kept sections and heightmaps leave when their section is gone (before, at 32 768 entries), after 120 s unread inside a zone and 10 s outside one; frames after 60 s, or 2 s while no views overlap. A batch that was never ended releases after 10 s.
- **Instrumentation** (`HORIZON_CHUNK_STATS=<seconds>` logs one JSON line): lookups, hits, bytes, make time and time saved, drops by reason (gone, old, budget), wasted entries, reuse distances, compression work, queued bytes, overlapping players. `HORIZON_CHUNK_CACHE=legacy` runs the original policy; other tokens are in `chunk_cache.rs`.

Unchanged by design: protocol, chunk order, compression settings and thresholds, the bytes sent. A section moves to a new address when edited (`Arc::make_mut`), so a changed block, biome or light never finds its old wire; a kept column's heightmaps are valid only for the same section addresses.

## Results (final build, base vs branch, mean of 2 alternating rounds)

| Scenario | MSPT avg / P95 / P99, base | branch | RSS MB, base | branch | CPU % | chunks/s |
| --- | --- | --- | --- | --- | --- | --- |
| 1 explorer | 2.34 / 4.94 / 6.44 | 2.33 / 4.88 / 6.38 | 706 | **672** | 42.2 / 42.6 | 44.4 / 44.4 |
| 4 dispersed | 10.36 / 14.98 / 17.44 | 10.34 / 14.96 / 16.79 | 1004 | **921** | 194 / 194 | 162 / 162 |
| 10 dispersed | 23.53 / 29.63 / 32.92 | 23.50 / 29.31 / 34.84 | 1344 | **1275** | 459 / 458 | 380 / 380 |
| 25 dispersed | 49.80 / 60.44 / 65.58 | 49.70 / 59.90 / 64.84 | 1949 | **1912** | 739 / 743 | 525 / 527 |
| 4 clustered | 2.72 / 3.92 / 6.00 | 2.68 / 3.92 / 5.93 | 691 | **678** | 10.9 / 11.4 | 42.7 / 42.7 |
| 10 clustered | 3.16 / 4.28 / 5.72 | 3.15 / 4.29 / 5.71 | 685 | **672** | 10.3 / 10.9 | 101 / 101 |
| 25 clustered | 3.83 / 4.96 / 6.20 | 3.95 / 5.15 / 6.27 | 664 | 668 | 11.9 / 11.9 | 252 / 252 |
| 10, leave and rejoin (3 every 30 s) | 3.23 / 4.30 / 5.96 | 3.31 / 4.50 / 6.39 | 683 | **675** | 10.8 / 12.0 | 101 / 101 |
| 8 + 2 that never read | 2.95 / 4.07 / 5.87 | 2.96 / 4.08 / 5.75 | 697 | **677** | 10.4 / 10.8 | 82 / 82 |
| 10, half hop to the End and back | 5.02 / 7.94 / 14.43 | 5.15 / 8.32 / 14.34 | 842 | 848 | 26.0 / 26.3 | 224 / 224 |
| 10 building (block changes) | 2.63 / 3.34 / 4.31 | 2.66 / 3.29 / 4.03 | 569 | **562** | 7.7 / 8.0 | - |

The 10-building and the 4-exploring-from-the-spawn runs (RSS 1045 → 959 MB, MSPT 10.39 → 10.32) were measured with the first build of the branch (one global overlap gate), not the final one.
Work is equal on both sides in every row (chunks a second within 1 %). Boxes differ between rows, rounds
differ by about ±0.1 ms at 25 clustered players, so a delta under 0.15 ms there is noise.

Cache effectiveness, branch (100 s windows): 25 clustered: sections 99.6 % hit, frames 93 %, heightmaps 93 %, about 10 s of CPU saved against 0.9 s of compression, 13 % of kept entries never read, kept 57 MiB. 4 dispersed: 18 MiB peak (the join burst before the players move apart), nothing kept at the end. Compressed bytes are unchanged (6.7 kB a chunk both sides).

## Not changed, and why

- **Queued network buffers.** Each connection copies the shared compressed frame into its own output buffer. Peak queued bytes over all players were 2 to 7 MiB in every scenario, including the one with two players that never read, so sharing the frame without a copy would save little and would need a vectored write path and, with encryption, a copy anyway.
- **Per-worker caches** (128 sections each) and **protected terrain bodies** (8 MiB): counted, small.
- **Direct encoding for single-use terrain** is what the batch already does: with no zone, nothing outlives its batch.
- **Not run**: Paper/vanilla/Fabric comparisons (not wanted), rendering, a real WAN slow client (the `--no-read` bots stand in).
