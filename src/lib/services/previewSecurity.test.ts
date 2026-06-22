// @vitest-environment jsdom

import { describe, expect, it } from "vitest";
import {
  finalizeHtmlPreview,
  prepareHtmlPreview,
  sanitizeMarkdownForShell,
} from "./previewSecurity";
import { isExternalUrl, isRemoteAsset, resolveWorkspaceRelative } from "./previewPaths";

describe("Markdown preview security", () => {
  it("removes active content and defers image loading outside the shell DOM", () => {
    const clean = sanitizeMarkdownForShell(
      '<script>alert(1)</script><img src="https://example.com/tracker.png" onerror="alert(2)"><a href="javascript:alert(3)" ping="https://example.com">bad</a>',
    );
    const template = document.createElement("template");
    template.innerHTML = clean;
    expect(template.content.querySelector("script")).toBeNull();
    const image = template.content.querySelector("img");
    expect(image?.hasAttribute("src")).toBe(false);
    expect(image?.getAttribute("data-preview-src")).toBe(
      "https://example.com/tracker.png",
    );
    const anchor = template.content.querySelector("a");
    expect(anchor?.hasAttribute("href")).toBe(false);
    expect(anchor?.hasAttribute("ping")).toBe(false);
  });
});

describe("isolated HTML preview security", () => {
  it("strips scripts, event handlers, navigation, and nested browsing contexts", () => {
    const parsed = prepareHtmlPreview(
      '<meta http-equiv="refresh" content="0;url=https://example.com"><script>alert(1)</script><iframe src="https://example.com"></iframe><form action="https://example.com"><button>send</button></form><img src="https://example.com/image.png" onerror="alert(2)"><a href="javascript:alert(3)" ping="https://example.com">bad</a>',
    );
    const clean = finalizeHtmlPreview(parsed);
    expect(clean).not.toMatch(/<script|<iframe|<form|onerror=|javascript:|http-equiv="refresh"/i);
    expect(clean).toContain('src="https://example.com/image.png"');
    expect(clean).toContain("script-src 'none'");
    expect(clean).toContain("connect-src 'none'");
  });

  it("allows passive remote images and stylesheets in the isolated document", () => {
    const parsed = prepareHtmlPreview(
      '<link rel="stylesheet" href="https://example.com/theme.css"><img src="https://example.com/image.png">',
    );
    const clean = finalizeHtmlPreview(parsed);
    expect(clean).toContain("https://example.com/theme.css");
    expect(clean).toContain("https://example.com/image.png");
  });
});

describe("preview URL policy", () => {
  it("rejects traversal and active URL schemes", () => {
    expect(resolveWorkspaceRelative("docs/readme.md", "../../secret.txt")).toBeNull();
    expect(resolveWorkspaceRelative("docs/readme.md", "javascript:alert(1)")).toBeNull();
    expect(resolveWorkspaceRelative("docs/readme.md", "%2e%2e/%2e%2e/secret.txt")).toBeNull();
    expect(isExternalUrl("javascript:alert(1)")).toBe(false);
    expect(isRemoteAsset("data:text/html,<script>alert(1)</script>")).toBe(false);
  });
});
