---
name: api-design
description: Use when designing or reviewing an HTTP API. Resource-oriented URLs, the right status codes, consistent error bodies, pagination and versioning.
---

# API Design

## Overview

Design HTTP APIs that are predictable for the people who call them.

## Resources and URLs

Plural nouns for collections (`/invoices`), an id for one item (`/invoices/42`). Use HTTP methods
for the verbs: GET reads, POST creates, PATCH changes, DELETE removes.

## Status codes

200 and 201 for success, 400 for a bad request, 401 and 403 for auth, 404 when missing, 409 for
a conflict, 422 for failed validation, 500 only for your own bugs.

## Errors

One error body everywhere: a machine-readable code, a human message, and the field at fault.

## Pagination

Cursor-based for large or changing collections. Return the next cursor in the response.

## Versioning

Put the major version in the path or a header. Never break a published version.
