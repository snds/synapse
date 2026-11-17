---
name: browser-testing
description: Use when you need to test a local web application in a real browser. Start the dev server, drive the page with Playwright, take screenshots, and read the browser console logs.
---

# Browser Testing

## Overview

Check a web app the way a user sees it: in a browser, with Playwright.

## Start the server

Start the dev server in the background and wait until the port answers before testing.

## Drive the page

```python
from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    page = browser.new_page()
    page.goto("http://localhost:5173")
    page.wait_for_load_state("networkidle")
    page.screenshot(path="home.png", full_page=True)
```

## Find elements

Take a screenshot or read the page's content first, then pick selectors from what is actually
rendered. Prefer roles and visible text over CSS classes.

## Console logs

Capture `console` messages and page errors; a clean screenshot can hide a script error.

## Clean up

Close the browser and stop the server when done.
