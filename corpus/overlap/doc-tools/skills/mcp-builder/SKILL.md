---
name: mcp-builder
description: Guide for creating high-quality MCP (Model Context Protocol) servers that enable agents to interact with external services through well-designed tools. Use when building MCP servers to integrate external APIs or services, in Python (FastMCP) or Node/TypeScript (MCP SDK).
license: Complete terms in LICENSE.txt
---

# MCP Server Development Guide

## Overview

Create MCP servers that let agents interact with external services through well-designed tools.
Quality is measured by how well an agent can accomplish real tasks with them.

## Phase 1: Research and planning

- Study the service's API documentation: endpoints, authentication, rate limits.
- Build tools for workflows, not just thin wrappers around API endpoints.
- Plan clear tool names, descriptions and input schemas.

## Phase 2: Implementation

- TypeScript: the MCP SDK with zod for input validation.
- Python: FastMCP with pydantic models.
- Return concise responses by default; offer a detailed format when needed.
- Make error messages actionable, telling the agent what to try next.
- Support pagination for large result sets.

## Phase 3: Review and test

Test the server with the MCP Inspector.

## Phase 4: Evaluations

Write ten realistic, read-only questions that need several tool calls, with verifiable answers.
