# Feature Set 3: Query Preprocessing, TTRPG Content Classification, Combat Tracker, Session Timeline

Four runtime and ingestion-time systems: search query preprocessing (typo correction + synonym expansion), TTRPG content classification during document ingestion, live combat state management, and session timeline/notes tracking.

## End-to-End Flow

```
SEARCH PATH (query preprocessing):
  User query: "firball damge"
      |
      v
  [1] QueryPipeline::process(query)               <- query-preprocessing/
      |-- normalize: trim, lowercase -> "firball damge"
      |-- TypoCorrector::correct() via SymSpell
      |     |-- Layered dictionaries: English (82K) + TTRPG corpus (10x boost) + bigrams
      |     |-- Protected words skip list (game-specific terms)
      |     \-- "firball damge" -> "fireball damage"
      |-- SynonymMap::expand()
      |     |-- Multi-way: "hp" <-> "hit points" <-> "health"
      |     |-- One-way: "dragon" -> ["wyrm", "drake"]
      |     |-- TTRPG defaults: 60+ synonym groups
      |     \-- "fireball damage" -> ExpandedQuery with OR-groups
      |-- Output:
      |     text_for_embedding: "fireball damage"     (vector search)
      |     expanded: "(fireball) AND (damage OR harm)" (BM25 search)
      |     corrections: [{original: "firball", corrected: "fireball", distance: 1}]

INGESTION PATH (content classification):
  Extracted document text
      |
      v
  [2] GameSystem detection                         <- ttrpg-classification/
      |-- game_detector.rs: 20 GameSystem variants
      |     (DnD5e, PF2e, CoC, BitD, Fate, GURPS, Mothership, ...)
      |-- Pattern matching on system-specific terminology
      |-- Confidence scoring per system
      |
      v
  [3] Content classification pipeline              <- ttrpg-classification/
      |-- ContentMode::classify(text)
      |     Crunch (1.2x) / Fluff (1.0x) / Mixed (1.1x) / Example (0.9x) / Optional / Fiction (0.85x)
      |-- StatBlockParser::detect(text)
      |     Identifies creature stat blocks (AC, HP, abilities)
      |-- DiceExtractor::extract(text)
      |     Parses "2d6+3", "DC 15 Wisdom save", modifiers
      |-- RandomTableParser::parse(text)
      |     Detects roll tables (d100 encounter tables, loot tables)
      |-- BoundaryScorer::find_best_split(text, target, window)
      |     9 boundary types ranked by priority (SectionHeader 0.95 -> Fallback 0.10)
      |-- TTRPGClassifier orchestrates all sub-classifiers
      |
      v
  [4] Enriched metadata stored with chunks

SESSION PATH (combat + timeline):
  GM starts a session
      |
      v
  [5] SessionManager::create_session()             <- combat-session/
      |-- GameSession with SessionTimeline + NotesManager
      |-- SessionStatus: Active / Paused / Ended / Planned
      |
      v
  [6] Combat flow                                  <- combat-session/session/combat.rs
      |-- start_combat() -> CombatState
      |-- add_combatant(name, initiative, type, hp)
      |     |-- Combatant: id, initiative, HP, AC, ConditionTracker
      |     |-- CombatantType: Player / NPC / Monster / Ally / Environment
      |-- sort_initiative() -> turn order
      |-- advance_turn() -> next combatant
      |-- log_event(CombatEvent) -> round, turn, actor, event_type
      |     CombatEventType: Attack / Damage / Healing / Death / Stabilized / ...
      |-- Condition tracking per combatant:
      |     ConditionDuration: Turns(n) / Rounds(n) / UntilSave{dc, type} / Permanent / ...
      |     Auto-removal on expiry, stacking rules, immunities
      |-- end_combat()
      |
      v
  [7] Timeline tracking                            <- combat-session/session/timeline.rs
      |-- SessionTimeline::add_event(TimelineEvent)
      |     |-- 30+ TimelineEventType variants:
      |     |     Session: Start/Pause/Resume/End
      |     |     Combat: Start/End/Round/Turn/Damage/Healing/Death
      |     |     Notes: Added/Edited/Deleted
      |     |     NPC: Interaction/Dialogue/Mood
      |     |     Location: Change, SceneChange
      |     |     Player: Action/Roll/SkillCheck/SavingThrow
      |     |     Conditions: Applied/Removed/Expired
      |     |     Items: Acquired/Used/Lost
      |     |-- EventSeverity: Trace / Info / Notable / Important / Critical
      |     |-- Each event: id, timestamp, description, actors, metadata
      |-- generate_summary() -> TimelineSummary
      |
      v
  [8] Notes management                             <- combat-session/session/notes.rs
      |-- SessionNote with NoteCategory:
      |     General / Combat / Character / Location / Plot / Quest /
      |     Loot / Rules / Meta / Worldbuilding / Dialogue / Secret
      |-- Tag-based organization + entity linking (EntityType)
      |-- Search within notes
      |-- AI-powered categorization
      |
      v
  [9] Session planning                             <- combat-session/session/plan_types.rs
      |-- SessionPlan with PacingBeat, PlannedEncounter, NarrativeBeat
      |-- SessionPlanStatus state machine: Draft -> Ready -> InProgress -> Completed
      |-- Transition validation (can_transition_to)
      |
      v
  [10] Summary generation                          <- combat-session/session_summary.rs
       |-- SessionSummary: key_events, combat_outcomes, npcs_encountered,
       |     locations_visited, loot_acquired, xp_awarded
       |-- CombatOutcome: description, victory, casualties, notable_moments
       |-- "Previously on..." recap text generation
```

## Subdirectories

### query-preprocessing/ (9 files, 2,509 lines)

Complete search query preprocessing pipeline: SymSpell-based typo correction with layered dictionaries, bidirectional synonym expansion with TTRPG defaults, and dictionary rebuild infrastructure.

| File | Lines | Purpose |
|------|------:|---------|
| `mod.rs` | 62 | Module root with re-exports |
| `pipeline.rs` | 306 | `QueryPipeline` orchestrator: normalize -> correct -> expand. `ProcessedQuery` output with `text_for_embedding` (for vectors) and `expanded` (for BM25) |
| `typo.rs` | 281 | `TypoCorrector` using SymSpell with 3 dictionary layers: English base (82K words), TTRPG corpus (10x frequency boost), bigrams. Protected words skip list |
| `synonyms.rs` | 597 | `SynonymMap` with multi-way (`hp` <-> `hit points` <-> `health`) and one-way (`dragon` -> `wyrm`, `drake`) synonyms. `ExpandedQuery` with OR-groups for BM25. 60+ default TTRPG synonym groups. TOML serialization |
| `config.rs` | 207 | `PreprocessConfig`, `TypoConfig` (max edit distance, min word length, dictionary paths), `SynonymConfig` (max expansions, defaults toggle) |
| `dictionary.rs` | 383 | `DictionaryGenerator` builds TTRPG corpus dictionaries from indexed content. Frequency counting, bigram extraction |
| `rebuild.rs` | 476 | `DictionaryRebuildService` for scheduled dictionary updates. Reads indexed content, generates frequency data, writes to disk |
| `paths.rs` | 163 | File path utilities: `ensure_user_data_dir()`, corpus/bigram dictionary paths under `~/.local/share/ttrpg-assistant/` |
| `error.rs` | 34 | `PreprocessError` and `PreprocessResult` type alias |

**Dictionary layering:**

| Layer | Source | Frequency Boost | Purpose |
|-------|--------|----------------|---------|
| English base | Bundled frequency dict (82K words) | 1x | General spelling |
| TTRPG corpus | Generated from indexed documents | 10x | Domain terms never get "corrected" away |
| Bigrams | Generated from indexed documents | 1x | Compound word support |

**Synonym expansion output format:**
```
Input: "fireball damage"
Output: ExpandedQuery {
    terms: [
        TermExpansion { original: "fireball", synonyms: ["fire bolt"] },
        TermExpansion { original: "damage", synonyms: ["harm"] },
    ]
}
-> BM25 query: "(fireball OR fire bolt) AND (damage OR harm)"
-> Embedding text: "fireball damage" (corrected, not expanded)
```

### ttrpg-classification/ (9 files, 5,520 lines)

TTRPG content analysis during document ingestion: game system detection (20 systems), content mode classification (crunch vs fluff vs fiction), stat block parsing, dice expression extraction, random table detection, and semantic boundary scoring.

| File | Lines | Purpose |
|------|------:|---------|
| `mod.rs` | 81 | Module root with re-exports |
| `game_detector.rs` | 780 | `GameSystem` enum (20 variants: DnD5e, PF2e, CoC, BitD, Fate, GURPS, Traveller, Mothership, ...). Pattern-matched detection with confidence scoring. System-specific terminology matching |
| `content_mode.rs` | 990 | `ContentMode` classification: Crunch (rules, stats) / Fluff (lore, narrative) / Mixed / Example / Optional / Fiction. Search weight multipliers (Crunch 1.2x, Fiction 0.85x). Semantic vs keyword search preference |
| `classifier.rs` | 548 | `TTRPGClassifier` orchestrating all sub-classifiers. Imports `StatBlockParser` and `RandomTableParser` |
| `stat_block.rs` | 557 | `StatBlockParser` for creature/NPC stat blocks: AC, HP, ability scores, challenge rating detection |
| `dice_extractor.rs` | 1,006 | `DiceExtractor` and `DiceExpression`: parses `2d6+3`, `1d20-1`, DC checks (`DC 15 Wisdom save`), standalone modifiers (`+2 to hit`). Standard die sides: d4/d6/d8/d10/d12/d20/d100 |
| `random_table.rs` | 349 | `RandomTableParser` for roll/encounter tables (d100 tables, loot tables) |
| `boundary_scorer.rs` | 793 | `BoundaryScorer` with 9 boundary types ranked by priority. Finds optimal split points for semantic chunking. Types: SectionHeader (0.95) > DoubleNewline (0.85) > AllCapsLine (0.80) > BulletStart (0.70) > SentenceCapital (0.60) > TransitionWord (0.50) > SentenceEnd (0.40) > ClauseBoundary (0.20) > Fallback (0.10) |
| `attribute_extractor.rs` | 416 | `AttributeExtractor` for TTRPG-specific term detection. Imports `GameVocabulary` and `DnD5eVocabulary` from vocabulary module (extracted in feature-set-2) |

**Game systems supported (20):**

| Category | Systems |
|----------|---------|
| D&D family | DnD5e, DnDClassic, OSR |
| Pathfinder | Pathfinder2e, Pathfinder1e |
| Horror | CallOfCthulhu, DeltaGreen, Mothership |
| Narrative | Fate, PbtA, BladesInTheDark, ForgedInTheDark |
| Sci-fi | Traveller, CypherSystem |
| Other | SavageWorlds, GURPS, WorldOfDarkness, Shadowrun, YearZeroEngine, Other |

**ContentMode search weights:**

| Mode | Weight | Prefers Semantic | Description |
|------|--------|-----------------|-------------|
| Crunch | 1.2x | No | Rules, stats, dice notation |
| Mixed | 1.1x | No | Both mechanical and narrative |
| Fluff | 1.0x | Yes | Lore, flavor, descriptions |
| Optional | 0.95x | No | Variant rules, house rules |
| Example | 0.9x | No | Play examples, GM-player dialogue |
| Fiction | 0.85x | Yes | In-universe narrative passages |

### combat-session/ (10 files, 6,200 lines)

Live game session management: combat state with initiative tracking, advanced condition system with duration/stacking/immunity, session timeline with 30+ event types, note-taking with AI categorization, session planning with pacing beats, and summary generation.

| File | Lines | Purpose |
|------|------:|---------|
| **session/combat.rs** | 524 | `CombatState` (turn order, rounds, events), `Combatant` (initiative, HP, AC, condition tracker, immunities), `CombatEvent` (round, turn, actor, event_type), `CombatantType` (Player/NPC/Monster/Ally/Environment), `CombatEventType` (12 variants) |
| **session/conditions.rs** | 1,141 | `AdvancedCondition` with rich duration tracking: `ConditionDuration` (Turns/Rounds/Minutes/Hours/EndOfNextTurn/StartOfNextTurn/UntilSave{dc,type,timing}/UntilRemoved/Permanent/Custom). `ConditionTracker` with auto-removal, stacking rules. `ConditionTemplates` for standard D&D conditions. `SaveTiming` (EndOfTurn/StartOfTurn/OnDamage/OnAction) |
| **session/timeline.rs** | 678 | `SessionTimeline` with `TimelineEvent` tracking. 30+ `TimelineEventType` variants across 8 categories. `EventSeverity` (Trace/Info/Notable/Important/Critical). `TimelineSummary` generation |
| **session/notes.rs** | 807 | `SessionNote` with `NoteCategory` (13 variants: General/Combat/Character/Location/Plot/Quest/Loot/Rules/Meta/Worldbuilding/Dialogue/Secret/Custom). `NotesManager` with CRUD, tag organization, entity linking (`EntityType`), search, AI categorization |
| **session/plan_types.rs** | 991 | `SessionPlan` with `PacingBeat`, `PlannedEncounter`, `NarrativeBeat`. `SessionPlanStatus` state machine (Draft -> Ready -> InProgress -> Completed/Canceled) with transition validation |
| **session/mod.rs** | 41 | Module declarations |
| **session_manager.rs** | 1,385 | `SessionManager` orchestrator: `GameSession` lifecycle, `CombatState` management, `SessionTimeline` per session, `NotesManager`. Uses `RwLock<HashMap>` for thread-safe state. Re-exports combat types for backward compat |
| **session_summary.rs** | 315 | `SessionSummary` with key_events, `CombatOutcome` (description/victory/casualties/notable_moments), NPCs encountered, locations, loot, XP, "Previously on..." recap |
| **database/combat.rs** | 94 | `CombatState` persistence to SQLite via `CombatStateRecord` |
| **database/sessions.rs** | 224 | `SessionRecord`, `SessionNoteRecord`, `SessionEventRecord` persistence |

**Combat state machine:**
```
No Combat -> start_combat() -> Active
Active -> advance_turn() -> Active (next combatant)
Active -> pause_combat() -> Paused
Paused -> resume_combat() -> Active
Active -> end_combat() -> Ended
```

**Condition duration types (12):**

| Duration | Example |
|----------|---------|
| `Turns(n)` | Stunned for 2 turns |
| `Rounds(n)` | Bless for 10 rounds |
| `Minutes(n)` | Invisibility for 10 minutes |
| `Hours(n)` | Mage Armor for 8 hours |
| `EndOfNextTurn` | Stunned until end of next turn |
| `StartOfNextTurn` | Frightened until start of next turn |
| `EndOfSourceTurn` | Held until end of caster's turn |
| `UntilSave{dc, type, timing}` | DC 15 Wisdom save at end of each turn |
| `UntilRemoved` | Curse until Remove Curse |
| `UntilTrigger(desc)` | Until the sun sets |
| `Permanent` | Until dispelled |
| `Custom(desc)` | Free-text description |

## How the Four Systems Relate

| Aspect | Query Preprocessing | TTRPG Classification | Combat Tracker | Session Timeline |
|--------|-------------------|---------------------|----------------|-----------------|
| **Layer** | Search runtime | Document ingestion | Live session | Live session |
| **Input** | User search query | Extracted document text | GM commands | Session events |
| **Output** | Corrected + expanded query | Content metadata + splits | Combat state | Event history |
| **State** | Stateful (dictionaries loaded) | Stateless | Stateful (RwLock) | Stateful (RwLock) |
| **Persistence** | Dictionary files on disk | Stored with chunks | SQLite | In-memory + SQLite |
| **External deps** | symspell, serde, toml | regex, lazy_static | chrono, uuid | chrono, uuid |
| **Local deps** | Self-contained | vocabulary/ (feature-set-2) | session/conditions | session/combat, timeline, notes |

**Cross-feature dependencies:**
- **Combat + Session Timeline** are tightly coupled: `session_manager.rs` imports from both and orchestrates them
- **Combat + Conditions** are tightly coupled: each `Combatant` has an embedded `ConditionTracker`
- **Query Preprocessing** and **TTRPG Classification** are fully independent of each other and of combat/session
- **TTRPG Classification** depends on `vocabulary/` from feature-set-2 (via `attribute_extractor.rs`)

## Import Graph

```
query-preprocessing/
  mod.rs (re-exports)
    |-- pipeline.rs    <- config, error, synonyms, typo
    |-- typo.rs        <- config, error
    |-- synonyms.rs    <- error
    |-- rebuild.rs     <- dictionary, paths, pipeline
    |-- dictionary.rs  <- error
    |-- config.rs      [LEAF]
    |-- paths.rs       [LEAF]
    \-- error.rs       [LEAF]

ttrpg-classification/
  mod.rs (re-exports)
    |-- classifier.rs       <- stat_block, random_table
    |-- attribute_extractor.rs <- vocabulary::{GameVocabulary, DnD5eVocabulary}  [in feature-set-2]
    |-- game_detector.rs    [LEAF]
    |-- content_mode.rs     [LEAF]
    |-- stat_block.rs       [LEAF]
    |-- random_table.rs     [LEAF]
    |-- boundary_scorer.rs  [LEAF]
    \-- dice_extractor.rs   [LEAF]

combat-session/
  session_manager.rs (ORCHESTRATOR)
    |-- session::conditions::{AdvancedCondition, ConditionDuration, ConditionTemplates}
    |-- session::timeline::{EventSeverity, SessionTimeline, TimelineEvent, TimelineEventType}
    |-- session::notes::{EntityType, NoteCategory, NotesManager, SessionNote}
    |-- session::combat::{CombatEvent, CombatState, Combatant, ...}  [re-exported]
    |
    session/mod.rs
    |-- combat.rs      <- conditions::ConditionTracker
    |-- conditions.rs  [LEAF]
    |-- timeline.rs    [LEAF]
    |-- notes.rs       [LEAF]
    \-- plan_types.rs  [LEAF]
    |
    session_summary.rs [LEAF]
    |
    database/combat.rs   <- models::CombatStateRecord, Database
    database/sessions.rs <- models::{SessionRecord, SessionNoteRecord, SessionEventRecord}, Database
```

## File Count Summary

| Subdir | Files | Lines | Layer |
|--------|------:|------:|-------|
| `query-preprocessing/` | 9 | 2,509 | Search query correction + synonym expansion |
| `ttrpg-classification/` | 9 | 5,520 | Content analysis + game system detection |
| `combat-session/` | 10 | 6,200 | Combat state + timeline + notes + planning |
| **Total** | **28** | **14,229** | |
