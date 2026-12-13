# Structured Extraction

## BONES Gap Addressed

| BONES Gap | Status | What's Missing |
|-----------|--------|----------------|
| `InstructorExtractor` | Stub | Has config + imports; `extract()` raises `NotImplementedError` |

## What TTTTRPS Has Instead

A comprehensive rule-based TTRPG content analysis pipeline — 10 classifiers, parsers, and extractors plus a 6-module vocabulary system. Rather than using an LLM (Instructor pattern) to extract structured data, TTTTRPS uses domain-specific regex patterns and vocabulary matching for fast, free, deterministic extraction.

### Classifiers

| Type | File | Purpose |
|------|------|---------|
| `TTRPGClassifier` | `classifier.rs` | Tags text chunks with `TTRPGElementType`: StatBlock, RandomTable, Spell, ReadAloudText, etc. |
| `ContentModeClassifier` | `content_mode.rs` | Crunch (rules) vs Fluff (narrative) vs Example classification |
| `GameSystem` / `detect_game_system()` | `game_detector.rs` | Auto-detects D&D 5e, Pathfinder 2e, Call of Cthulhu, etc. |

### Parsers

| Type | File | Purpose |
|------|------|---------|
| `StatBlockParser` | `stat_block.rs` | Creature stat blocks → `StatBlockData` (abilities, features, speed, AC, HP) |
| `RandomTableParser` | `random_table.rs` | Roll tables → `RandomTableData` with entries and dice notation |

### Extractors

| Type | File | Purpose |
|------|------|---------|
| `AttributeExtractor` | `attribute_extractor.rs` | Damage types, conditions, alignments with confidence scores |
| `BoundaryScorer` | `boundary_scorer.rs` | Semantic split point quality scoring |
| `CrossReferenceExtractor` | `cross_reference.rs` | Page/chapter/table/figure reference detection |
| `DiceExtractor` | `dice_extractor.rs` | Dice notation parsing (2d6+3, DC 15, advantage/disadvantage) |

### Vocabulary System (6 modules)

| Module | Purpose |
|--------|---------|
| `vocabulary/data.rs` | Static term lists: classes, races, system terms, publishers |
| `vocabulary/systems.rs` | `GameVocabulary` trait + D&D 5e / PF2e implementations |
| `vocabulary/detection.rs` | Genre, content category, publisher detection |
| `vocabulary/query.rs` | Query expansion, fuzzy matching, spell correction, stop words |
| `vocabulary/patterns.rs` | Source book, header, dice pattern regex detection |
| `vocabulary/config.rs` | Chunking and fusion configuration constants |

## Key Files (17)

All files in `src/ingestion/ttrpg/` including `mod.rs` and the full `vocabulary/` subtree.

## How It Differs From BONES

BONES `InstructorExtractor` envisions:
```python
class InstructorExtractor:
    def extract(self, prompt, output_type) -> ExtractionResult:
        raise NotImplementedError
```

This would use the [Instructor](https://github.com/jxnl/instructor) library to get structured Pydantic models from an LLM.

TTTTRPS instead uses **rule-based extraction**:
- **No LLM cost** — classifiers use regex + vocabulary matching
- **Deterministic** — same input always produces same output
- **Fast** — no API calls, runs locally at CPU speed
- **Domain-specialized** — understands stat blocks, dice notation, game systems natively
- **Vocabulary-driven** — term lists for 6+ game systems, expandable

The tradeoff: less flexible for novel content types (adding a new parser requires code), but more reliable and cost-free for known TTRPG patterns.
