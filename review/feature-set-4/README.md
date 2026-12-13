# Feature Set 4: BONES Gap Analysis -- Features Missing from BONES

Source: `/mnt/mrgr/dev/TTTRPS/meili-dev/TTTRPS/src-tauri/src/` (the original TTTRPS Tauri+Leptos codebase).

96 files, 63,032 lines across 7 subdirectories. These are the features that BONES either lacks entirely or has only stub/CRUD implementations for. Every file was copied verbatim from the TTTRPS meili-dev branch.

## Feature Inventory

| Priority | Feature | TTTRPS | BONES Status | Subdir | Files | Lines |
|----------|---------|--------|-------------|--------|------:|------:|
| **High** | Archetype Registry | Hierarchical trait/role system with setting packs, LRU cache, Meilisearch | Missing | `archetype-registry/` | 12 | 12,228 |
| **High** | Campaign Generation | Multi-phase orchestration, grounding, citations, wizard, world state | Basic CRUD only | `campaign-generation/` | 39 | 25,447 |
| **High** | Personality Blending | Context-aware switching, weighted interpolation, gameplay context detection | Extraction only | `personality-blending/` | 15 | 11,317 |
| **High** | Location Generation | Template + AI location/dungeon generation | Missing | `location-generation/` | 3 | 2,049 |
| **High** | Meilisearch Chat | RAG-powered conversational search with citations | Missing | `meilisearch-chat/` | 5 | 2,078 |
| **High** | TTRPG Search Pipeline | Query parsing, RRF ranking, antonym penalty, expansion | Basic expansion only | `ttrpg-search-pipeline/` | 8 | 3,667 |
| **High** | Character Generation | 10-system character sheet framework with backstory | Missing | `character-generation/` | 14 | 6,246 |
| Medium | Conversation Management | Thread persistence + grounding | Missing | (inside campaign-generation/) | 4 | 1,953 |
| Medium | Setting Packs | Configuration containers for world-specific overrides | Missing | (inside archetype-registry/) | 2 | 2,774 |
| Medium | Quick Reference Cards | DM reference card generation | Missing | (inside campaign-generation/) | 1 | 1,288 |
| Medium | Dice Rolling Engine | Full expression evaluation, not just parsing | Missing | (inside campaign-generation/) | 1 | 750 |

## Subdirectories

### archetype-registry/ (12 files, 12,228 lines)

Hierarchical character trait/role system that serves as the single source of truth for archetype data. Integrates with personality blending, NPC generation, and name generation through a unified resolution pipeline.

| File | Lines | Purpose |
|------|------:|---------|
| `vocabulary.rs` | 1,453 | `VocabularyBankManager` -- bank storage, phrase retrieval with filtering, overlay merging, session-based anti-repetition tracking |
| `setting_pack_loader.rs` | 1,406 | Load YAML/JSON setting pack definitions, validate, merge |
| `setting_pack.rs` | 1,368 | `SettingPack` configuration containers: personality affinity overrides, name pools, vocabulary, NPC role distributions per game world |
| `types.rs` | 1,342 | `Archetype`, `ArchetypeId`, `ArchetypeCategory`, `PersonalityAffinity`, `NamingCultureWeight` |
| `cache.rs` | 1,257 | LRU cache for resolved archetypes with dependency-based invalidation |
| `resolver.rs` | 1,224 | `ArchetypeResolver` -- priority-based merging: Role > Race > Class > Setting > Direct ID |
| `resolution.rs` | 1,115 | Resolution queries and algorithms for multi-step archetype lookup |
| `integration.rs` | 934 | Integration layer bridging archetype registry to personality blender, NPC generator, name generator |
| `registry.rs` | 893 | `ArchetypeRegistry` -- central coordination with event system for change notifications |
| `meilisearch.rs` | 481 | Meilisearch index integration for fast archetype/vocabulary discovery |
| `mod.rs` | 461 | Module root with architecture docs and re-exports |
| `error.rs` | 294 | Error types for all archetype operations |

**Resolution hierarchy:**
```
Query: "dwarf_merchant" in Forgotten Realms
    |
    v
[1] Direct ID lookup -> ArchetypeCache (LRU)
    miss ->
[2] Role resolution ("merchant") -> base traits
    |
[3] Race overlay ("dwarf") -> personality affinity, naming culture
    |
[4] Class overlay (if any) -> stat tendencies
    |
[5] Setting pack ("forgotten_realms") -> world-specific overrides
    |
    v
Resolved Archetype (cached for next query)
```

**Setting pack structure:**
```
SettingPack {
    id: "forgotten_realms",
    personality_overrides: { "dwarf_merchant": [Affinity("stubborn", 0.8)] },
    naming_culture_weights: { "dwarvish": 1.0, "common": 0.3 },
    vocabulary_banks: ["dwarvish_merchant", "waterdeep_common"],
    npc_role_distribution: { "merchant": 0.3, "guard": 0.2, ... },
}
```

---

### campaign-generation/ (39 files, 25,447 lines)

End-to-end campaign generation framework with multi-phase orchestration, LLM-powered content creation, rulebook grounding with citations, conversation threading, and supporting systems (dice, random tables, quick reference cards, recaps, cheat sheets).

**Sub-modules:**

#### generation/ (10 files, 6,354 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `templates.rs` | 1,488 | `GenerationTemplate` and `TemplateRegistry` -- LLM prompt templates for campaign content |
| `orchestrator.rs` | 819 | `GenerationOrchestrator` -- coordinates template loading, context assembly, LLM calls, trust assignment |
| `context.rs` | 633 | `ContextAssembler` -- gathers campaign state, world state, NPC relationships for LLM context |
| `trust.rs` | 640 | `TrustAssigner` -- confidence scoring for generated content |
| `arc_gen.rs` | 651 | Plot arc generation with multi-phase narrative structure |
| `party_gen.rs` | 586 | Party composition generation with role balance |
| `character_gen.rs` | 556 | Character generation within campaign context |
| `acceptance.rs` | 538 | Generated content validation and acceptance pipeline |
| `session_gen.rs` | 511 | Session planning and encounter generation |
| `npc_gen.rs` | 432 | NPC generation for campaigns with relationship wiring |
| `mod.rs` | - | Module root |

#### conversation/ (4 files, 1,953 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `manager.rs` | 915 | Thread persistence, message history, NPC roleplay state |
| `types.rs` | 677 | Chat message structures, conversation metadata |
| `ai.rs` | 361 | AI response generation with grounding context |
| `mod.rs` | - | Module root |

#### grounding/ (5 files, 2,318 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `rulebook_linker.rs` | 764 | Detect rulebook references (page, chapter, spell, monster), search Meilisearch, build citations |
| `flavour_searcher.rs` | 669 | Find thematic content (lore, descriptions) via search for context enrichment |
| `citation_builder.rs` | 456 | Build structured citations with source, page, confidence |
| `usage_tracker.rs` | 429 | Track which citations/references have been used to avoid repetition |
| `mod.rs` | - | Module root |

#### wizard/ (3 files, 1,700 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `types.rs` | 909 | Multi-phase wizard step types, progression state |
| `manager.rs` | 791 | Wizard flow orchestration, step validation, state transitions |
| `mod.rs` | - | Module root |

#### Campaign core files (17 files, 13,122 lines)

| File | Lines | Purpose |
|------|------:|---------|
| `quick_reference.rs` | 1,288 | DM quick reference card generation (encounter tables, NPC stats, conditions) |
| `recap.rs` | 1,275 | "Previously on..." session recap generation |
| `cheat_sheet.rs` | 1,136 | DM cheat sheet generation (rules summaries, common DCs) |
| `relationships.rs` | 1,112 | `RelationshipManager` + `EntityGraph` -- NPC relationship graphs with typed edges |
| `world_state.rs` | 1,009 | `WorldStateManager` -- track locations, NPCs, events, in-game date, faction state |
| `random_table.rs` | 961 | Random encounter/loot table evaluation with weighted probability |
| `versioning.rs` | 786 | `VersionManager` -- campaign version control with diffs |
| `dice.rs` | 750 | `DiceNotation` parser + `DiceRoller` evaluator (2d6+3, d%, d66, compound expressions) |
| `meilisearch_client.rs` | 747 | Meilisearch integration for campaign entity search |
| `phase_types.rs` | 684 | Campaign phase definitions (setup, rising action, climax, resolution) |
| `milestone_types.rs` | 638 | Campaign milestone tracking (story beats, player achievements) |
| `arc_types.rs` | 602 | Plot arc type structures (main quest, side quest, character arc) |
| `migration.rs` | 474 | Campaign data migration between versions |
| `meilisearch_indexes.rs` | 272 | Index configurations for campaign entities |
| `pipeline/mod.rs` | 199 | `CampaignIntent` and `PipelineError` for generation pipeline |
| `mod.rs` | - | Module root with 39 re-exports |

**Generation orchestration flow:**
```
Wizard step (e.g., "Generate main plot arc")
    |
    v
[1] TemplateRegistry.get(TemplateType::ArcGeneration)
    |
    v
[2] ContextAssembler.assemble(campaign_id)
    |-- WorldState (locations, NPCs, factions)
    |-- Existing arcs, relationships, history
    |-- RulebookLinker.find_relevant_rules()
    |-- FlavourSearcher.find_thematic_content()
    |
    v
[3] LLMRouter.chat(template + context)
    |
    v
[4] TrustAssigner.score(generated_content)
    |-- Citation confidence (grounded in rulebooks?)
    |-- Consistency check (contradicts world state?)
    |-- Quality heuristics
    |
    v
[5] Acceptance pipeline
    |-- Validation
    |-- WorldState.apply(changes)
    |-- ConversationManager.persist(thread)
    |-- CitationBuilder.build() -> stored citations
```

---

### personality-blending/ (15 files, 11,317 lines)

Dynamic personality blending system: context-aware personality switching, weighted interpolation across all personality dimensions, LRU-cached blend results, setting-specific personality templates, and gameplay context detection.

| File | Lines | Purpose |
|------|------:|---------|
| `application.rs` | 1,149 | `PersonalityApplicationManager` -- apply blended personality to NPC dialogue, narration, chat responses |
| `templates.rs` | 1,047 | `SettingTemplate` struct with validation, base profile + override layers |
| `blender.rs` | 974 | `PersonalityBlender` -- weighted interpolation engine with LRU cache (capacity 100). Numeric: weighted average. Categorical: highest-weight selection. Lists: proportional selection. Tone: normalized to sum=1.0. Formality: clamped [1,10] |
| `types.rs` | 957 | `BlendComponent`, `PersonalityId`, `SettingPersonalityTemplate`, newtype ID wrappers |
| `template_store.rs` | 914 | Meilisearch-backed template persistence with LRU cache |
| `context_keywords.rs` | 827 | `ContextDetector` -- keyword-based gameplay context detection (combat, social, exploration, downtime) |
| `template_loader.rs` | 805 | YAML file loading, import/export for personality templates |
| `meilisearch.rs` | 721 | Meilisearch index configuration for personality search |
| `blend_rules.rs` | 688 | `BlendRuleStore` -- configurable blending rules with Meilisearch backend |
| `personality_base.rs` | 640 | `PersonalityProfile`, `PersonalityTrait`, `SpeechPatterns`, `BehavioralTendencies` -- base types |
| `context.rs` | 605 | `GameplayContext` enum (Combat, Social, Exploration, Downtime, Roleplay, Mystery, Travel, Rest) |
| `context_detector.rs` | 587 | `GameplayContextDetector` with session state integration -- analyzes conversation + combat state to detect context |
| `errors.rs` | 568 | `BlendError`, `PersonalityExtensionError` -- comprehensive error types |
| `contextual.rs` | 436 | Context-aware personality selection -- auto-adjusts personality blend based on detected gameplay context |
| `mod.rs` | 399 | Module root with 3-phase architecture docs |

**Blending rules by field type:**

| Field Type | Blending Strategy | Example |
|-----------|-------------------|---------|
| Numeric (formality, trait intensity) | Weighted average | 0.7 * 8 + 0.3 * 3 = 6.5 |
| Categorical (tone, mood) | Highest-weight component wins | Combat tone from warrior (0.7) beats scholar (0.3) |
| List (phrases, vocabulary) | Proportional selection | 70% warrior phrases + 30% scholar phrases |
| Tone scores | Normalized to sum=1.0 | {stern: 0.5, warm: 0.3, neutral: 0.2} |
| Formality (1-10) | Weighted average, clamped | max(1, min(10, weighted_avg)) |

**Context-aware switching:**
```
Session state (combat active, NPC present, etc.)
    |
    v
GameplayContextDetector::detect()
    |-- Keyword analysis of recent messages
    |-- Combat state check (CombatStatus::Active?)
    |-- NPC interaction check
    |-- Location context
    |
    v
GameplayContext::Combat | Social | Exploration | ...
    |
    v
PersonalityBlender::blend(base_profile, context_weights)
    |-- LRU cache hit? -> return cached
    |-- Miss -> interpolate -> cache -> return
```

---

### location-generation/ (3 files, 2,049 lines)

Template + AI location generation for taverns, dungeons, cities, wilderness, and other points of interest. Each location includes descriptions, features, inhabitants, secrets, encounters, and connected locations.

| File | Lines | Purpose |
|------|------:|---------|
| `mod.rs` | 1,126 | `LocationGenerator` -- procedural + AI-enhanced generation, room descriptions, NPC placement, encounter wiring |
| `types.rs` | 477 | `Location`, `LocationType`, `Feature`, `Inhabitant`, `Secret`, `Encounter`, `Connection` |
| `data.rs` | 446 | Location templates and presets by type (tavern, dungeon, city, forest, temple, castle, ...) |

**Generated location structure:**
```
Location {
    name: "The Rusty Anchor",
    location_type: Tavern,
    description: "...",
    atmosphere: "Dim, smoky, smells of roasted meat...",
    features: [
        Feature { name: "Stone fireplace", interactive: true, description: "..." },
        Feature { name: "Dartboard", interactive: true, description: "..." },
    ],
    inhabitants: [
        Inhabitant { name: "Marta", role: "Barkeep", personality: "...", secret: Some("...") },
    ],
    secrets: [ Secret { description: "Trapdoor under the bar", difficulty: 15 } ],
    encounters: [ Encounter { trigger: "After midnight", description: "..." } ],
    connections: [ Connection { to: "Docks District", description: "..." } ],
}
```

---

### meilisearch-chat/ (5 files, 2,078 lines)

RAG-powered conversational search using Meilisearch's Chat API. The DM asks context-aware questions and gets responses with automatic citations from indexed rules and lore.

| File | Lines | Purpose |
|------|------:|---------|
| `config.rs` | 583 | `ChatWorkspaceSettings`, `ChatProviderConfig` -- configure LLM source (OpenAI, vLLM/Ollama, Azure, Grok), model, system prompt |
| `client.rs` | 551 | `MeilisearchChatClient` -- HTTP + SSE streaming to Meilisearch chat endpoint, tool calling for structured search |
| `mod.rs` | 424 | `DMChatManager` -- DM-specific workspace manager, initializes chat workspace with DM system prompt |
| `types.rs` | 423 | `ChatCompletionRequest`, `StreamChunk`, `ParsedToolCall`, `SearchProgressArgs`, `SearchSourcesArgs` |
| `prompts.rs` | 97 | Default DM system prompt, search tool descriptions, index parameter config |

**Chat flow:**
```
DM: "What are the grapple rules?"
    |
    v
[1] DMChatManager.chat(workspace, message)
    |
    v
[2] MeilisearchChatClient.stream_chat()
    |-- POST /workspaces/{workspace}/chat/completions
    |-- SSE stream with tool calls
    |     |-- tool_call: search(q="grapple rules", index="rulebook-chunks")
    |     |-- Meilisearch searches indexed content
    |     |-- Returns matching chunks with source metadata
    |
    v
[3] Stream response with inline citations
    "To grapple, make a Strength (Athletics) check contested by
     the target's Strength (Athletics) or Dexterity (Acrobatics)
     check [PHB p.195]..."
```

---

### ttrpg-search-pipeline/ (8 files, 3,667 lines)

Intelligent search for TTRPG content: query parsing with constraint extraction, synonym/abbreviation expansion, Reciprocal Rank Fusion (RRF) ranking combining keyword + semantic scores, antonym penalty scoring, and background indexing.

| File | Lines | Purpose |
|------|------:|---------|
| `ttrpg_constants.rs` | 1,291 | Static vocabulary: traits, classes, races, conditions, damage types, spell schools -- used for query expansion and attribute detection |
| `query_expansion.rs` | 681 | Synonym and abbreviation expansion (ac -> armor class, hp -> hit points) |
| `result_ranker.rs` | 392 | `ResultRanker` with `RankingConfig` -- RRF fusion (k=60), configurable semantic/keyword weights (default 0.6/0.4), attribute match bonus, exact match boost, antonym penalty, hard-exclude veto |
| `index_queue.rs` | 373 | Background async indexing queue with configurable retry logic |
| `query_parser.rs` | 361 | `QueryParser` -- extract constraints: negation (`-undead`), required attributes (`+fire`), quoted phrases |
| `attribute_filter.rs` | 319 | Build Meilisearch filter strings from parsed constraints |
| `antonym_mapper.rs` | 221 | `AntonymMapper` -- map traits to antonyms (brave<->cowardly, lawful<->chaotic) for penalty scoring |
| `mod.rs` | 29 | Module root with re-exports |

**RRF scoring formula:**
```
ScoreBreakdown {
    semantic_score:       1 / (k + semantic_rank),          // k=60
    keyword_score:        1 / (k + keyword_rank),
    attribute_match_bonus: +0.2 per matched required attribute,
    exact_match_boost:     +0.3 for exact entity name match,
    antonym_penalty:       -penalty for antonym presence,
    final_score:          0.6*semantic + 0.4*keyword + bonuses - penalties,
}
```

**Query parsing examples:**
```
Input: "+fire -undead dragon"
Parsed: QueryConstraints {
    required: ["fire"],
    excluded: ["undead"],
    terms: ["dragon"],
}
-> Meilisearch filter: "damage_type = 'fire' AND creature_type != 'undead'"
-> Search: "dragon" with semantic + keyword ranking
-> Antonym check: results mentioning "ice" get -0.15 penalty (fire<->ice)
```

---

### character-generation/ (14 files, 6,246 lines)

Multi-system character generation framework with trait-based system abstraction. 10 TTRPG systems supported with system-specific character sheet generation and LLM-powered backstory generation.

| File | Lines | Purpose |
|------|------:|---------|
| `mod.rs` | 339 | `Character`, `GameSystem`, `GenerationOptions`, `CharacterGenerator` trait, error types |
| `backstory.rs` | 724 | `BackstoryGenerator` -- LLM-powered backstory creation from character traits + world context |
| `prompts.rs` | 616 | System-specific LLM prompts for character generation (stat rolling, class selection, equipment) |
| **systems/dnd5e.rs** | 840 | D&D 5e: ability scores (4d6 drop lowest), races, classes, backgrounds, proficiencies, spell selection |
| **systems/pf2e.rs** | 685 | Pathfinder 2e: ancestry, heritage, class, feats, skill training |
| **systems/coc.rs** | 477 | Call of Cthulhu: characteristics (3d6 x5), skills, occupation, sanity |
| **systems/warhammer.rs** | 473 | Warhammer Fantasy: career, race modifiers, skills, talents |
| **systems/shadowrun.rs** | 451 | Shadowrun: priority system, metatype, magic/tech, contacts, karma |
| **systems/wod.rs** | 418 | World of Darkness: attributes, abilities, virtues, backgrounds, blood potency |
| **systems/cyberpunk.rs** | 385 | Cyberpunk RED: stats, role abilities, lifepath, cyberware |
| **systems/fate.rs** | 323 | Fate Core: high concept, trouble, aspects, approaches, stunts |
| **systems/dungeon_world.rs** | 278 | Dungeon World (PbtA): playbooks, moves, bonds, look, gear |
| **systems/gurps.rs** | 269 | GURPS: point-buy attributes, advantages, disadvantages, skills |
| **systems/mod.rs** | 168 | `SystemGenerator` trait, system dispatch factory |

**Supported systems:**

| System | Generator | Key Mechanic |
|--------|-----------|--------------|
| D&D 5e | `Dnd5eGenerator` | 4d6 drop lowest, 6 abilities, class/race/background |
| Pathfinder 2e | `Pf2eGenerator` | Ancestry + heritage + class + background feats |
| Call of Cthulhu | `CocGenerator` | 3d6 x 5 characteristics, occupation skills |
| Warhammer | `WarhammerGenerator` | Career system, race modifiers |
| Shadowrun | `ShadowrunGenerator` | Priority matrix, metatype, magic/tech |
| World of Darkness | `WodGenerator` | Attributes/abilities/virtues/backgrounds |
| Cyberpunk RED | `CyberpunkGenerator` | Stats, role abilities, lifepath |
| Fate Core | `FateGenerator` | High concept + trouble + 3 aspects + stunts |
| Dungeon World | `DungeonWorldGenerator` | Playbooks + moves + bonds |
| GURPS | `GurpsGenerator` | Point-buy attributes + advantages/disadvantages |

---

## Cross-Feature Dependencies

```
ArchetypeRegistry
    |-- PersonalityBlender (queries for trait affinities)
    |-- NPCGenerator (queries for role mappings)
    |-- NameGenerator (queries for naming culture weights)
    |-- SettingPacks (overrides per game world)
    |-- VocabularyBanks (phrase collections)
    \-- Meilisearch (fast lookup)

CampaignGeneration
    |-- GenerationOrchestrator -> LLMRouter (chat calls)
    |-- ContextAssembler -> WorldState, Relationships
    |-- Grounding -> SearchClient (Meilisearch), CitationBuilder
    |-- ConversationManager -> thread persistence
    |-- Wizard -> step-based flow management
    \-- DiceRoller, RandomTables, QuickRef, Recaps, CheatSheets

PersonalityBlending
    |-- PersonalityBlender -> PersonalityProfile (from personality_base)
    |-- ContextDetector -> GameplayContext (Combat/Social/Exploration/...)
    |-- TemplateStore -> Meilisearch (template persistence)
    |-- BlendRuleStore -> Meilisearch (blend rule persistence)
    \-- LRU cache (capacity 100, async mutex)

MeilisearchChat
    |-- DMChatManager -> MeilisearchChatClient (HTTP + SSE)
    |-- ChatWorkspaceSettings -> ProviderConfig (LLM source selection)
    \-- Tool calling -> Meilisearch search indexes

TTRPGSearchPipeline
    |-- QueryParser -> QueryConstraints
    |-- QueryExpansion -> synonym/abbreviation resolution
    |-- ResultRanker -> RRF fusion + antonym penalty
    |-- AntonymMapper -> trait antonym lookup
    \-- IndexQueue -> background async indexing

CharacterGeneration
    |-- CharacterGenerator trait -> 10 SystemGenerator impls
    |-- BackstoryGenerator -> LLMRouter (backstory text)
    \-- Prompts module -> system-specific LLM prompts
```

## BONES vs TTTRPS Feature Comparison

| Feature | TTTRPS Implementation | BONES Status | Gap Size |
|---------|----------------------|-------------|----------|
| **Archetype Registry** | 12 files, 12,228 lines. Hierarchical resolution (Role>Race>Class>Setting>ID), LRU cache, Meilisearch, setting packs, vocabulary banks | Missing entirely | Major |
| **Campaign Generation** | 39 files, 25,447 lines. Multi-phase orchestrator, 10-file generation engine, 5-file grounding layer with citations, conversation threading, wizard, dice, random tables, quick ref, recaps, cheat sheets, world state, relationships, versioning | Basic CRUD only (create/read/update/delete campaigns, no generation) | Critical |
| **Personality Blending** | 15 files, 11,317 lines. Weighted interpolation (numeric/categorical/list), 8 gameplay contexts, LRU cache, Meilisearch templates, YAML loading, context detection from session state + keywords | Extraction only (extracts personality from text, no blending or context-aware switching) | Major |
| **Location Generation** | 3 files, 2,049 lines. Template + AI generation for 8+ location types, inhabitants, secrets, encounters, connections | Missing entirely | Moderate |
| **Meilisearch Chat** | 5 files, 2,078 lines. RAG-powered conversational search with SSE streaming, tool calling, inline citations from indexed rules/lore, multi-provider support | Missing entirely | Major |
| **TTRPG Search** | 8 files, 3,667 lines. Query parsing with negation/required constraints, RRF ranking (k=60, 0.6/0.4 semantic/keyword), antonym penalty, async indexing queue | Basic query expansion only (synonyms, no ranking, no constraints, no antonyms) | Moderate |
| **Character Generation** | 14 files, 6,246 lines. 10 system-specific generators (D&D 5e, PF2e, CoC, Shadowrun, Warhammer, WoD, Cyberpunk, Fate, Dungeon World, GURPS) with backstory | Missing entirely | Major |
| **Conversation Mgmt** | 4 files, 1,953 lines. Thread persistence, grounding context, NPC roleplay state | Missing | Moderate |
| **Setting Packs** | 2 files, 2,774 lines. Configuration containers for world-specific overrides | Missing | Moderate |
| **Quick Reference** | 1 file, 1,288 lines. DM reference card generation | Missing | Minor |
| **Dice Engine** | 1 file, 750 lines. Full expression evaluation (2d6+3, d%, d66) | Missing (parsing exists in BONES but no evaluation) | Minor |

## File Count Summary

| Subdir | Files | Lines | Primary Feature |
|--------|------:|------:|-----------------|
| `archetype-registry/` | 12 | 12,228 | Hierarchical archetype system + setting packs |
| `campaign-generation/` | 39 | 25,447 | Multi-phase generation + conversation + grounding |
| `personality-blending/` | 15 | 11,317 | Context-aware personality interpolation |
| `location-generation/` | 3 | 2,049 | Template + AI location generation |
| `meilisearch-chat/` | 5 | 2,078 | RAG-powered conversational search |
| `ttrpg-search-pipeline/` | 8 | 3,667 | Query parsing + RRF ranking + antonym penalty |
| `character-generation/` | 14 | 6,246 | 10-system character sheet framework |
| **Total** | **96** | **63,032** | |
