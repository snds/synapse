---
name: webapp-testing
description: Toolkit for interacting with and testing local web applications using Playwright. Supports verifying frontend functionality, debugging UI behaviour, capturing browser screenshots, and viewing browser logs.
license: Complete terms in LICENSE.txt
---

# Web Application Testing

To test local web applications, write native Python Playwright scripts.

## Server lifecycle

Start the server first and wait for it to be ready. A helper script can start one or more servers,
wait for their ports, run your test, and shut them down.

## Reconnaissance, then action

1. Navigate and wait for `networkidle`.
2. Take a screenshot or inspect the rendered DOM.
3. Identify selectors from the rendered state.
4. Execute actions with the discovered selectors.

```python
from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    page = browser.new_page()
    page.goto("http://localhost:5173")
    page.wait_for_load_state("networkidle")
    page.screenshot(path="/tmp/inspect.png", full_page=True)
    browser.close()
```

## Logs

Listen for console messages to catch script errors the screenshot doesn't show.

## Best practices

Use descriptive selectors: text, role, or ids. Always close the browser.
