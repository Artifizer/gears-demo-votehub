---
status: proposed
date: 2026-12-21
---

# ADR-0013: Voting methods as in-process plugins registered in Types Registry

**ID**: `vh-adr-voting-methods-as-plugins`

## Context and Problem Statement

The issue: "Start with single choice, multiple choice and rating. Each in-process plugin
defines ballot validation, counting rules and schemas for the voting form and results."
The PRD lists more methods for later (ranking, free text; PRD §4.2).

## Decision Drivers

* Adding a method must not change Election Manager, Ballot Box or Results Engine.
* The UI should render forms and results from schemas.
* Demonstrate Types Registry for extensions.

## Considered Options

1. **Plugin trait + GTS registration**: each method is a crate implementing
   `VotingMethodV1` and registering its GTS type with JSON schemas.
2. A hard-coded enum of question types.

## Decision Outcome

Chosen option 1. `VotingMethodV1`: `config_schema`, `ballot_schema`, `result_schema`,
`validate_config`, `validate_choice`, `count(choices) -> result`. Methods are
discovered through Types Registry: the plugin type is
`gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~`, and each method is a
well-known instance of it (`gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods.single_choice.v1`,
`…~vh.votehub.methods.multiple_choice.v1`, `…~vh.votehub.methods.rating.v1`) and called in-process by Ballot Box and Results Engine. The SPA's builder and
voting form render from the schemas, with a dedicated component per known method.

### Consequences

* Good: NPS/ranking later = new crate + registration.
* Bad: plugins run in-process in every gear that needs them (linked into Ballot Box and
  Results Engine images).

## Traceability

#6713 "Voting methods", gears row Types Registry, `toolkit_gts`; PRD §4.2; DESIGN §5.
