# 0008. Light relationship graph in SQLite

Date: 2026-12-11
Status: Accepted

## Context
The AI benefits from navigating related passages, figures and identifiers. A full citation graph is fragile.

## Decision
Precompute edges at index time into an SQLite edges table: similar_to (more-like-this), references_figure, mentions_term (normalized identifiers), next/prev. Exposed via find_similar and get_related. No graph database.

## Consequences
Slower indexing and a recompute pass on changes. Doc-to-doc citations deferred.
