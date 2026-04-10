# Replacement Effects Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Implement replacement effect framework with commander zone choice, ETB replacements (enters tapped, enters with counters), and damage prevention hook.

**Architecture:** New ReplacementEffect type with pre-event hooks in move_object (zone changes), resolve (damage), and stack/action (ETB modifications). Commander replacement auto-registered for Commander format. EnginePrompt used for commander zone choice.

**Tech Stack:** Rust, existing crate structure.

---

## Task 1: Replacement Effect Types

Create `crates/mtg-types/src/replacement.rs`, add to lib.rs. Create `crates/mtg-engine/src/replacement.rs` with hook functions, add to lib.rs.

## Task 2: GameState + Zone Hook Integration

Add `replacement_effects` to GameState. Hook `check_zone_replacement` into `zones::move_object`. Hook `apply_etb_modifications` into stack.rs and action.rs after ETB.

## Task 3: Commander Zone Replacement

Auto-register in new_game for Commander format. Add CommanderZoneChoice to PromptKind. Handle in action.rs MakeChoice.

## Task 4: Test Cards & Scenario Tests

Add Bojuka Bog, Graypelt Refuge, Clockwork Beast. Scenario tests for enters tapped, enters with counters, commander choice.
