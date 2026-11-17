---
name: mcp-server-guide
description: Build an MCP server that gives an agent tools for an outside service or API. Plan the tools, implement them in TypeScript or Python with the official SDK, and test them with the inspector.
triggers: ["build an mcp server", "mcp tool", "model context protocol", "connect an api to the agent"]
---

# MCP server guide

An MCP server lets an agent call an outside service through well-made tools.

## Plan the tools

- Study the service's API and list the jobs an agent will want to do.
- Design tools around those jobs, not one tool per endpoint.
- Give each tool a clear name, a description, and an input schema.

## Implement

- TypeScript: the official SDK with zod schemas.
- Python: FastMCP with pydantic models.
- Return concise, readable results; offer a detailed format only when asked.
- Turn API errors into messages that tell the agent what to do next.
- Paginate long lists.

## Test

Run the server under the MCP inspector and call each tool by hand.
Then write a handful of realistic evaluation questions that need several tool calls to answer.
