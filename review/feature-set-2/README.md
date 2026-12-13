# Feature Set 2: Cross-Reference Extraction, Vocabulary System, NPC Dialect Transformations

Three interconnected TTRPG text processing systems: document cross-reference detection, game-specific vocabulary for ingestion enrichment, and NPC speech pattern generation with dialect transformation.

## End-to-End Flow

```
DOCUMENT INGESTION PATH:
  Extracted text (from kreuzberg/Claude)
      |
      v
  [1] CrossReferenceExtractor::extract(text)        <- cross-reference/
      |-- 5 reference types: Page, Chapter, Section, Table, Figure
      |-- Regex patterns with confidence scores (0.0-1.0)
      |-- Returns Vec<CrossReference> with offsets for linking
      |
      v
  [2] Vocabulary-enriched chunking                   <- vocabulary/
      |-- detect_genre_from_vocabulary(text)          (fantasy/horror/scifi/modern)
      |-- detect_content_category(text)               (rulebook/adventure/bestiary/...)
      |-- detect_publisher(text)                      (WotC/Paizo/Free League/...)
      |-- expand_query("ac damage")                   -> "armor class damage"
      |-- GameVocabulary trait for system-specific terms (D&D 5e, PF2e, ...)
      |
      v
  [3] Enriched metadata stored with chunks

NPC SPEECH GENERATION PATH:
  NPC generation request
      |
      v
  [4] VocabularyBank::get_greeting(formality, rng)   <- npc-dialect/vocabulary.rs
      |-- PhraseCategory: formal / casual / hostile
      |-- PhraseEntry with frequency weights + tags
      |-- Weighted random selection
      |-- Placeholder substitution: "{deity} preserve us!"
      |
      v
  [5] CulturalNamingRules::generate(gender, rng)     <- npc-dialect/names.rs
      |-- 7 NameStructure variants: GivenFamily, FamilyGiven, GivenEpithet,
      |     PrefixRootSuffix, ClanDescriptor, Patronymic, Matronymic
      |-- NameComponents: prefixes, roots, suffixes, titles, epithets
      |-- Gender-specific and gender-neutral components
      |-- Phonetic compatibility rules
      |
      v
  [6] DialectTransformer::transform(text, rng)       <- npc-dialect/dialects.rs
      |-- Vocabulary replacements (word-level)
      |-- Phonetic rules: PhoneticRule{from, to, frequency, word_boundary}
      |-- Grammatical rules: GrammaticalRule{pattern, replacement, order}
      |-- Intensity: Light (20%) / Moderate (50%) / Heavy (80%)
      |-- Thread-safe regex cache (RwLock<HashMap<String, Regex>>)
      |-- Returns DialectTransformResult{original, transformed, applied_rules}
      |
      v
  [7] VocabularyBankManager (archetype bridge)       <- npc-dialect/archetype/
      |-- Bank registration with validation
      |-- Session-based usage tracking (anti-repetition)
      |-- Bank merging with overlay precedence
      |-- Meilisearch persistence for indexed search
```

## Subdirectories

### cross-reference/ (1 file, 838 lines)

Self-contained cross-reference detection for TTRPG documents. No local dependencies -- only `regex` and `serde`.

| File | Purpose |
|------|---------|
| `cross_reference.rs` | `CrossReferenceExtractor` -- regex-based detection of 5 reference types (Page, Chapter, Section, Table, Figure) with confidence scores and character offsets |

**Reference types and pattern examples:**

| Type | Patterns | Confidence |
|------|----------|------------|
| Page | `see page 47`, `p. 15`, `pp. 15-20`, `pages 47 and 48` | 0.85-0.95 |
| Chapter | `see Chapter 3`, `Chapter VII`, `Ch. 3` | 0.80-0.95 |
| Section | `see the 'Combat' section`, `refer to Rules section` | 0.75-0.90 |
| Table | `see Table 1-3`, `roll on Table 5` | 0.80-0.95 |
| Figure | `see Figure 2`, `Fig. 4` | 0.80-0.95 |

**Key types:**
- `CrossReference` -- detected reference with `ref_type`, `ref_target`, `confidence`, `start_offset`, `end_offset`
- `CrossReferenceExtractor` -- stateless extractor with compiled `ReferencePatterns`
- `ReferenceType` -- enum: Page, Chapter, Section, Table, Figure

### vocabulary/ (7 files, 2,902 lines)

TTRPG-specific vocabulary knowledge base used during document ingestion. Provides term recognition, genre detection, query expansion, and system-specific vocabulary for 11+ game systems.

| File | Lines | Purpose |
|------|------:|---------|
| `mod.rs` | 143 | Module root with comprehensive re-exports |
| `data.rs` | 1,141 | Static vocabulary lists: genres, classes (fantasy/horror/modern/scifi), races, system-specific terms (D&D 5e, PF2e, CoC, BitD, Fate, GURPS, Traveller, Mothership, Delta Green, Savage Worlds, PbtA), equipment, backgrounds, publishers |
| `systems.rs` | 420 | `GameVocabulary` trait + `DnD5eVocabulary` and `Pf2eVocabulary` implementations with damage types, conditions, ability scores, spell schools |
| `query.rs` | 646 | Query expansion (`expand_query`), abbreviation resolution (`ac` -> `armor class`), fuzzy matching, stop word filtering, spell-like pattern detection |
| `patterns.rs` | 339 | Source book detection (PHB, DMG, MM, etc.), header pattern recognition, dice notation parsing (`2d6+3`), stat block identification |
| `detection.rs` | 127 | Genre detection from vocabulary, content category detection, publisher detection |
| `config.rs` | 86 | Chunking constants (target 1200 chars, overlap 150), fusion weights, search config |

**Game systems with dedicated vocabulary:**

| System | Constant | Key Terms |
|--------|----------|-----------|
| D&D 5e | `DND5E_TERMS` | Advantage, proficiency bonus, spell slots, hit dice, ... |
| Pathfinder 2e | `PF2E_TERMS` | Three-action economy, ancestry, heritage, ... |
| Call of Cthulhu | `COC_TERMS` | Sanity, mythos, luck, ... |
| Blades in the Dark | `BITD_TERMS` | Scores, heat, coin, tier, ... |
| FATE | `FATE_TERMS` | Aspects, fate points, stunts, ... |
| + 6 more | ... | ... |

**Query expansion examples:**
- `ac damage` -> `armor class damage`
- `hp healing` -> `hit points healing`
- `str check` -> `strength check`

### npc-dialect/ (11 files, 7,908 lines)

NPC speech generation system: vocabulary banks for categorized phrases, cultural naming rules, dialect transformation engine, and the archetype vocabulary bridge.

| File | Lines | Purpose |
|------|------:|---------|
| **npc_gen/mod.rs** | 264 | Module root with architecture documentation |
| **npc_gen/vocabulary.rs** | 840 | `VocabularyBank` with `PhraseCategory` (formal/casual/hostile), `PhraseEntry` with frequency weights + tags, `Formality` enum, `SpeechPattern`, weighted selection, placeholder substitution |
| **npc_gen/names.rs** | 986 | `CulturalNamingRules` with 7 `NameStructure` variants, `NameComponents` (prefixes/roots/suffixes/titles/epithets), gender rules, phonetic compatibility |
| **npc_gen/dialects.rs** | 1,002 | `DialectDefinition` (phonetic rules, grammatical rules, vocabulary replacements, exclamation templates, proverbs, interjections), `DialectTransformer` with intensity-gated probabilistic application, `DialectTransformResult`, global regex cache |
| **npc_gen/generator.rs** | 929 | `NPC` struct, `NPCRole` enum, LLM-assisted NPC generation, relationship/plot hook creation |
| **npc_gen/errors.rs** | 487 | `DialectError`, `VocabularyError`, `NameGenerationError` -- domain-specific error types |
| **npc_gen/file_utils.rs** | 515 | Async YAML file loading utilities with caching |
| **npc_gen/indexes.rs** | 440 | Meilisearch index configurations for vocabulary/names/dialects |
| **npc_gen/memory_indexes.rs** | 532 | In-memory index fallback (no external search engine) |
| **archetype/vocabulary.rs** | 1,445 | `VocabularyBankManager` -- archetype registry bridge: bank storage, phrase retrieval with filtering, overlay merging, session-based anti-repetition tracking |
| **archetype/mod.rs** | 463 | Archetype module root with re-exports |

**Dialect transformation pipeline:**

```
Input text: "The weather is fine today!"
    |
    v
[1] Vocabulary replacements (word-for-word swaps)
    "The weather is grand today!"
    |
    v
[2] Phonetic rules (regex substitution, probabilistic)
    "De weather is grand today!"   (th -> d at 50% probability)
    |
    v
[3] Grammatical rules (ordered regex, probabilistic)
    "De weather is grand today, so it is!"
    |
    v
Output: DialectTransformResult {
    original: "The weather is fine today!",
    transformed: "De weather is grand today, so it is!",
    dialect_id: "irish",
    intensity: Moderate,
    applied_rules: ["th_to_d", "affirmation_tag"]
}
```

**Intensity levels and rule application:**

| Level | Probability | Effect |
|-------|------------|--------|
| Light | 20% | Subtle hints -- most rules skipped |
| Moderate | 50% | Noticeable but readable (default) |
| Heavy | 80% | Thick dialect, may require effort |

Each rule has its own `frequency` (0.0-1.0) multiplied by the intensity probability. A rule with `frequency: 0.8` at `Moderate` intensity has an effective probability of `0.8 * 0.5 = 0.4` (40% chance of application).

**VocabularyBank phrase selection:**

```
VocabularyBank
  greetings:
    formal:  ["Hail, noble lord", "Well met, {title}"]    <- weighted random
    casual:  ["Hey there!", "What brings ye?"]
    hostile: ["State your business!", "You dare..."]
  farewells: ...
  exclamations: [{text, frequency, tags: ["nervous"]}]
  combat: [...]
  negotiation: [...]
  cultural_references: [...]
  speech_patterns: [{pattern, replacement, description}]
```

## How the Three Systems Relate

| Aspect | Cross-Reference | Vocabulary | NPC Dialect |
|--------|----------------|------------|-------------|
| **Layer** | Ingestion | Ingestion | Runtime NPC generation |
| **Input** | Extracted document text | Extracted document text / search queries | NPC speech text |
| **Output** | `Vec<CrossReference>` with offsets | Genre/category/publisher + expanded queries | Transformed speech with dialect |
| **External deps** | regex, serde | none (static data) | regex, rand, serde, once_cell |
| **Local deps** | none | none | `npc_gen/errors`, `archetype/error` |
| **Data source** | Regex patterns (compiled) | Static `&[&str]` arrays | YAML files (async loaded) |
| **Statefulness** | Stateless | Stateless | Stateful (regex cache, usage tracking) |
| **Thread safety** | N/A | N/A | `RwLock` regex cache, `tokio::sync::RwLock` for manager |

## Import Graph

```
cross-reference/
  cross_reference.rs  [LEAF -- no local imports]

vocabulary/
  mod.rs (re-exports)
    |-- data.rs         [LEAF -- static arrays]
    |-- systems.rs      [LEAF -- GameVocabulary trait + impls]
    |-- detection.rs    <- data.rs (GENRES, *_CLASSES, *_TERMS, PUBLISHERS, *_INDICATORS)
    |-- query.rs        <- data.rs (DND5E_TERMS, PF2E_TERMS, ...)
    |-- patterns.rs     [LEAF -- regex patterns]
    \-- config.rs       [LEAF -- constants]

npc-dialect/
  npc_gen/mod.rs (re-exports)
    |-- vocabulary.rs   <- errors.rs (VocabularyError)
    |-- names.rs        <- errors.rs (NameGenerationError)
    |-- dialects.rs     <- errors.rs (DialectError)
    |-- generator.rs    <- core::character_gen, core::llm (external to this closure)
    |-- errors.rs       [LEAF]
    |-- file_utils.rs   [LEAF]
    |-- indexes.rs      [LEAF -- Meilisearch index configs]
    \-- memory_indexes.rs [LEAF -- in-memory fallback]

  archetype/mod.rs (re-exports)
    \-- vocabulary.rs   <- archetype::error, archetype::setting_pack
                        <- npc_gen::INDEX_VOCABULARY_BANKS
                        <- core::wilysearch (Meilisearch client)
```

## File Count Summary

| Subdir | Files | Lines | Layer |
|--------|------:|------:|-------|
| `cross-reference/` | 1 | 838 | Document cross-reference detection |
| `vocabulary/` | 7 | 2,902 | TTRPG vocabulary knowledge base |
| `npc-dialect/` | 11 | 7,908 | NPC speech generation + dialect transformation |
| **Total** | **19** | **11,648** | |
