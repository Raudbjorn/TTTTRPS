# Chunking

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| `_naive_chunk()` | Placeholder | Splits on `\n\n` with fixed window; no semantic awareness |

## What TTTTRPS Has Instead

A TTRPG-aware semantic chunking system that understands document structure, content boundaries, and game-specific element types.

### SemanticChunker

The main chunker (`chunker.rs`) uses multiple signals to find optimal split points:

1. **BoundaryScorer** — Scores potential split positions by analyzing heading patterns, paragraph boundaries, list transitions, and TTRPG-specific markers (stat block headers, table delimiters, section transitions)
2. **ContentModeClassifier** — Labels chunks as `Crunch` (rules/mechanics), `Fluff` (narrative/lore), or `Example` (play examples). This prevents splitting mid-concept and drives downstream search weight tuning.
3. **TTRPGChunker** — Specialized variant that respects game element boundaries: never splits inside a stat block, keeps random table entries together, preserves spell descriptions as atomic units.

### Configuration

Chunking parameters come from the TTRPG vocabulary system (`ttrpg::vocabulary::chunking_config`), which provides domain-tuned defaults for:
- Min/max chunk sizes per content type
- Overlap ratios
- Header detection patterns
- Element boundary markers

## Key Files (4)

| File | Purpose |
|------|---------|
| `chunker.rs` | `SemanticChunker`, `TTRPGChunker`, `ChunkConfig` — semantic splitting with configurable strategies |
| `pipeline_models.rs` | `PipelineChunk`, `ExtractionResult` — intermediate types flowing through the pipeline |
| `ttrpg/boundary_scorer.rs` | `BoundaryScorer` — scores text positions for split quality using heading/list/element patterns |
| `ttrpg/content_mode.rs` | `ContentModeClassifier` — Crunch vs Fluff vs Example classification |

## How It Differs From BONES

BONES `_naive_chunk()`:
```python
def _naive_chunk(text: str, max_tokens: int = 512) -> list[str]:
    paragraphs = text.split("\n\n")
    # fixed-window concatenation
```

TTTTRPS chunking:
- **Boundary-aware**: Uses scored split points, not blind paragraph splitting
- **Content-type-preserving**: A stat block is never split across chunks
- **Metadata-enriched**: Each chunk carries content_type, page_number, section_path
- **Configurable per domain**: Different parameters for rules vs lore vs session notes
