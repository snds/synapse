# Domain and area map v1

**Status: approved by Sean on 2026-10-14** (D68), with cross-domain access per D67. It is applied through the migration plan and fix-back proposals, never by hand.

**From:** the first deep scan. The six skill passes each proposed areas for their domains. This document merges them and settles the questions that cross domains.

**Rules it follows (model v1):**

- Every domain holds areas.
- Each area has exactly one hub.
- Foundations load first, and lenses run after.
- Project-specific skills belong to their project, not to a domain.

**Shape:** 12 domains with areas, plus 1 foundation-only domain (science). About 37 areas. About 40 skills change place or tier, and about 15 merges are proposed. Nothing is applied until Sean approves.

## Decisions needed

| # | Question | Recommendation |
|---|---|---|
| 1 | **3D:** design or imaging? | **Imaging.** The 3D skills already load imaging foundations, and framework 12 governs them. They move with their hub, `lead-3d-designer`. |
| 2 | **Art direction:** `lead-art-director` is written for Legion but catches every "art direction" request | **Move the Legion content to the Legion project skill.** Keep no art-direction hub until there's general content. |
| 3 | **Design engineering:** `design-engineer` fits no single area, and 15 `fw-*` library skills disagree about their hub | **Make it a new design area, led by `design-engineer`.** It would own the UI-library skills (shadcn, Tailwind, Radix primitives and colors, Carbon, Lightning, Bootstrap). The runtime frameworks (React, Vue, Angular, Svelte, Web Components) stay in engineering → frontend. |
| 4 | **Design-systems hub:** `ds`, `ds-advisor`, `design-system-ops`, `ds-generation-pipeline` and `gen-manifest` all claim to lead | **`ds` leads.** `design-system-ops` merges into `ds` as an alias. `ds-advisor` becomes the doctrine spoke. `gen-manifest` merges into `ds-generation-pipeline`. |
| 5 | **Typography:** `type` and `lead-type-designer` | **One hub, `type`,** with `lead-type-designer` kept as an alias. |
| 6 | **Name collision:** data-science skills use `ds-`, the same prefix as design systems | **Add `data-*` aliases** to the data skills. Folders aren't renamed. |
| 7 | **Vision has no lead hub** by design | **Allow a foundation to lead an area in a domain with no lead.** That's a small model rule (proposed D66). Otherwise, split `vision-foundations` in two. |
| 8 | **Science** | **A foundation-only domain:** no areas and no lead. Its astrophysics skills become foundations. |
| 9 | **Security specialists** are tagged cross-cutting | **Re-tier the four sec-* skills to spokes** under `lead-security-architect`. Split `be-security-posture`'s duplicated parts into them. |
| 10 | **`qa` runs everywhere** | **`qa` is the quality domain's command entry,** and `lead-visual-qa` is the hub. Lenses attach only to the domains they serve, so no more `qa` after backend work. |

## Crossing domains: computer vision and visual review (Sean's condition, D67)

**Domains organize; they never wall off.** Any domain with visual output must reach computer vision easily, and vision must reach the design and imaging knowledge it needs to judge what it sees.

**How the map does it:**

- **Two shared capability areas** (`shared: true`) serve every domain:
  - **Vision → computer vision**, the engine: detection, segmentation, OCR, comparison, vision-language models.
  - **Quality → visual measurement**, the method: `visual-prove-engine` turns a capture into a measured verdict.
- **Visual areas declare `uses` links to both.** These load on demand, not as prerequisites, so routing stays cheap.
- **Lenses** (`governed_by`) still run the review after the work.

| Area | Uses computer vision for | Through |
|---|---|---|
| Design → type | Checking rendered text, glyph and spacing comparison, OCR of specimens | `uses` vision, visual measurement |
| Design → UI, graphic, icons | Screenshot comparison, contrast and alignment measurement, icon consistency | `uses` visual measurement; lenses after |
| Design → design engineering | Rendered components against the design, visual regression | `uses` visual measurement, vision |
| Design → motion | Frame and timing analysis from captures | `uses` visual measurement |
| Imaging → 3D, realtime photoreal | Render-versus-reference comparison, artifact detection | `uses` vision; `render-qa-toolkit` |
| Art direction (Legion, for now) | Matching work against reference boards | `uses` vision |
| Quality → visual review | Every lens that measures instead of guessing | `uses` visual measurement, which uses vision |
| Accessibility | Contrast, focus visibility and target size from screenshots | `uses` visual measurement |

**And the other way:** vision skills `uses` design foundations (perception, color, typography, hierarchy), imaging foundations (light, optics) and the accessibility rules when a judgment needs them.

**What the scan's trigger fix changes, and what it doesn't:** removing everyday words like "sort" and "tracking" from vision's triggers stops wrong loads. It doesn't remove access. The `uses` links carry that.

## The map

### Design

| Area | Hub | Members | Changes |
|---|---|---|---|
| Foundations | `design-foundations` | `found-color`, `found-composition`, `found-hierarchy`, `found-perception`, `found-typography` | Foundations, not an area. `lead-graphic-designer` stops calling itself the root. |
| UI | `lead-ui-designer` | 7 `uid-*` spokes | Spokes follow the elevation and hover decisions (theme 4) |
| Graphic | `lead-graphic-designer` | 8 `gd-*` spokes | `gd-typography` is split among type, foundations and print |
| Type | `type` | 7 `type-*` spokes | `lead-type-designer` merges in. Icon fonts leave. |
| Icons | `lead-icon-artist` | `lead-vector-designer`, `variable-icon-font-architect`, 4 `math-*` spokes, the font-pipeline skill | Two hubs drop to spokes. The three missing spokes are removed or written. |
| Design systems | `ds` | `ds-advisor`, `token-architecture`, `ai-design-systems`, `ds-source-watch`, `canonical-docs-voice`, `ds-generation-pipeline`, a component-behavior spoke, the 40 bundled skills | Decision 4. The bundle gets an override table that says where workspace doctrine wins. |
| Design engineering (new) | `design-engineer` | 7 UI-library skills | Decision 3 |
| Figma | `figma` | About 11 spokes after merges | Construction rules live once, in the hub's gates. Delete-and-recreate steps are removed. |
| UX | `lead-ux-designer` | 6 `ux-*` spokes, plus a new `ux-onboarding` | Trigger phrases move out of descriptions into `triggers` |
| Information architecture | `lead-information-architect` | 7 `ia-*` spokes | Absorbs `ux-information-architecture` (alias kept) |
| Information design | `lead-information-designer` | 7 `infod-*` spokes, plus a new `infod-data-tables` | Absorbs `ux-data-visualization`, and owns chart selection |
| Motion | `lead-motion-designer` | 9 `motion-*` spokes | `motion` is the command entry, not a second hub |

### Engineering

| Area | Hub | Members | Changes |
|---|---|---|---|
| Frontend | `lead-frontend-engineer` | `fe-*` spokes, plus the runtime `fw-*` skills (React, Vue, Angular, Svelte, Web Components) | Triggers added (theme 2). `fe-design-tokens` links to the design-systems token work. |
| Backend | `lead-backend-engineer` | 9 `be-*` spokes, plus `adobe-app-builder` re-tiered from hub to spoke | `be-security-posture` is cut down to backend hardening only |
| Platform | `lead-devops-engineer` | 6 `devops-*` spokes | Gap: incident response. Add "fix the failing CI build" triggers. |
| Mobile | `lead-mobile-engineer` | 4 `mobile-*` spokes | Spokes are thin |

`eng` stays the domain's command entry. `arch-guild` becomes a review lens. `python-cross-platform-gui` needs a decision: a spoke, or a project skill. `fw-dojo` waits for the sensitive-data cleanup (D65).

### Security

| Area | Hub | Members | Changes |
|---|---|---|---|
| Application security | `lead-security-architect` | `sec-threat-modeling`, `sec-authn-authz`, `sec-appsec-owasp`, `sec-supply-chain` | Decision 9. Gap: a privacy and compliance spoke. |

### Data

| Area | Hub | Members | Changes |
|---|---|---|---|
| Analysis | `lead-data-scientist` | 8 data spokes, plus a new `exploratory-analysis` | Decision 6. `science-foundations` becomes related, not a prerequisite. |
| LLM engineering | `ds-nlp-llm` | `ds-prompt-engineering` | Optional. The alternative is keeping both as spokes of Analysis. |

### Product

| Area | Hub | Members | Changes |
|---|---|---|---|
| Product management | `lead-product-manager` | 7 `pm-*` spokes, plus new `pm-requirements-spec` and `pm-delivery-planning` | Closes the "write a PRD" and "plan the sprint" gaps |

### Career

| Area | Hub | Members | Changes |
|---|---|---|---|
| Job search | `job-search-strategist` | `career-ops-job-search`, `job-application-optimizer` | The content lives outside the workspace (`~/.agents/skills`) and must come in for portability |

### Game

| Area | Hub | Members | Changes |
|---|---|---|---|
| Game design | `lead-game-designer` | `play-prove`, plus a new general `game-narrative-design` | The Legion context moves to the Legion project skill |
| Game engineering | `lead-game-developer` | None yet. Gameplay topics live in references. | Rendering spokes move to imaging. The hub becomes engine-neutral. |

### Imaging

| Area | Hub | Members | Changes |
|---|---|---|---|
| Realtime photoreal | `realtime-visual-craft` | 9 spokes, including the engine adapters | Domain set to imaging. `realtime-render-performance` loses its two wrong prerequisites. |
| GPU programming | `vgpu-webgpu` | `webgpu-advanced-rendering`, `glsl-shader-architect`, `threejs-materials-master`, `web-3d-extensions` | Re-tiered to hub. Add "explain this shader" triggers. |
| VFX | `vfx-atmosphere` (renamed from `threejs-vfx-atmosphere`) | `vfx-volumetrics`, `vfx-particle-systems` | Becomes engine-neutral |
| Space-scale rendering | `game-scale-traversal` | 3 renderers | Re-tiered to hub. Cuts the 14-skill chain. |
| 3D (moved from design) | `lead-3d-designer` | 6 `3d-*` spokes | Decision 1. Add "3D lighting for a product render" triggers. |

### Science (foundation-only)

The four core `sci-*` foundations, plus `sci-astro-*` re-tiered to foundations. No areas and no lead (decision 8).

### Vision

| Area | Hub | Members | Changes |
|---|---|---|---|
| Computer vision (**shared**) | `vision-foundations` (decision 7) | 5 `vis-*` spokes | A shared capability area: every visual domain reaches it through `uses`. Everyday words ("sort", "tracking", "segmentation") are removed from triggers. |

### Quality

| Area | Hub | Members | Changes |
|---|---|---|---|
| Visual review | `lead-visual-qa` | 13 `visual-qa-*` lenses, with two pairs merged | `qa` is the command entry (decision 10) |
| Visual measurement (**shared**) | `visual-prove-engine` | `visual-qa-toolkit`, `native-visual-eval`, `interactive-capture-eval`, `reference-video-review` | `render-qa-toolkit` sits beside it, owned by realtime photoreal |
| Assurance | `close-out` | `failure-mode-premortem`, `mission-fit`, `framework-check` | Moved from mixed labels |

### Accessibility

| Area | Hub | Members | Changes |
|---|---|---|---|
| Accessibility | `lead-accessibility-architect` | 8 `a11y-*` spokes | One source for success-criterion numbers (`a11y-legal-compliance`). `visual-qa-accessibility` defers here. |

### Workspace

| Area | Hub | Members | Changes |
|---|---|---|---|
| Session lifecycle | `session-end` | `workspace-bootstrap`, `today`, `reconcile`, `side-chat-handback`, `new-project`, `artifact-ingest` | The drift fixes in theme 5 |
| Vault maintenance | `optimize` | `health`, `self-improve`, `harness-map`, `skill-placement` | `skill-placement` points to framework 13 |
| Agent coordination | `intent-coordination` | `open-agent-engine`, `plan-ahead` | `plan-ahead` joins after the cleanup |

## Project skills (leave the domains)

**Moved to their projects** (`metadata.project`):

- `legion-project`, plus `legion-narrative-design` (the Legion part)
- `omni-project`
- `material-symbols-project`, `material-symbols-suite`, `material-symbols-svg-export`, `svg-font-extraction`, `google-fonts-scraper` (merges proposed among them)

**Waiting for the sensitive-data cleanup (D65):**

- two employer-named skills
- `fw-dojo`
- `github-guardrails`

## New spokes that close known gaps

| Spoke | Domain → area | Closes |
|---|---|---|
| `ux-onboarding` | Design → UX | "design an onboarding flow" |
| `infod-data-tables` | Design → information design | Table design (now split across skills) |
| `pm-requirements-spec` | Product | "write a product requirements doc" |
| `pm-delivery-planning` | Product | "plan the next sprint" |
| `exploratory-analysis` | Data → analysis | "analyze this CSV for outliers" |
| `game-narrative-design` | Game → game design | General narrative craft |
| A privacy and compliance spoke | Security | GDPR, HIPAA, data-subject rights |
| An incident response spoke | Engineering → platform | On-call and incident handling |

Two requests have no owner yet:

- **"turn these notes into a slide deck"**
- **"help me debug a memory leak in the React app"**, which needs triggers on `fe-performance` and `fw-react`.

## After approval

1. Write the approved map as domain files (`domains/<id>/DOMAIN.md`, per model v1 §3.2) in the migration plan.
2. Turn the moves, re-tiers, merges and new triggers into fix-back proposals, each with a diff.
3. Re-run the routing oracle after the changes. Every new trigger shows up as a measured difference.
