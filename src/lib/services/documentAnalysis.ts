import MarkdownIt from "markdown-it";
import taskLists from "markdown-it-task-lists";
import hljs from "highlight.js/lib/core";
import bash from "highlight.js/lib/languages/bash";
import css from "highlight.js/lib/languages/css";
import javascript from "highlight.js/lib/languages/javascript";
import json from "highlight.js/lib/languages/json";
import markdownLanguage from "highlight.js/lib/languages/markdown";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import type Token from "markdown-it/lib/token.mjs";
import type { DocumentHeading } from "$lib/types/analysis";

type LanguageFn = Parameters<typeof hljs.registerLanguage>[1];
export const maxPreviewSourceCharacters = 4 * 1024 * 1024;
const maxHighlightedCodeCharacters = 200_000;

hljs.registerLanguage("bash", bash as unknown as LanguageFn);
hljs.registerLanguage("css", css);
hljs.registerLanguage("html", xml);
hljs.registerLanguage("xml", xml);
hljs.registerLanguage("javascript", javascript);
hljs.registerLanguage("js", javascript);
hljs.registerLanguage("json", json);
hljs.registerLanguage("markdown", markdownLanguage);
hljs.registerLanguage("md", markdownLanguage);
hljs.registerLanguage("typescript", typescript);
hljs.registerLanguage("ts", typescript);

function escapeHtml(code: string): string {
  return code
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

const markdown: MarkdownIt = new MarkdownIt({
  html: false,
  linkify: true,
  typographer: false,
  highlight(code, language): string {
    if (code.length > maxHighlightedCodeCharacters) {
      return `<pre class="hljs"><code>${escapeHtml(code)}</code></pre>`;
    }
    if (language && hljs.getLanguage(language)) {
      return `<pre class="hljs"><code>${hljs.highlight(code, { language }).value}</code></pre>`;
    }
    return `<pre class="hljs"><code>${escapeHtml(code)}</code></pre>`;
  },
}).use(taskLists, { enabled: false, label: true });

function slugBase(text: string): string {
  return (
    text
      .toLowerCase()
      .trim()
      .replace(/<[^>]+>/g, "")
      .replace(/[^\p{L}\p{N}\s-]/gu, "")
      .replace(/\s+/g, "-")
      .replace(/-+/g, "-") || "section"
  );
}

function textFromInline(token: Token): string {
  return token.children?.map((child) => child.content).join("") ?? token.content;
}

function lineOffset(text: string, line: number): number {
  let offset = 0;
  for (let index = 0; index < line; index += 1) {
    const newline = text.indexOf("\n", offset);
    if (newline < 0) return text.length;
    offset = newline + 1;
  }
  return offset;
}

function nestHeadings(flat: DocumentHeading[]): DocumentHeading[] {
  const roots: DocumentHeading[] = [];
  const stack: DocumentHeading[] = [];
  for (const heading of flat) {
    while (stack.length && stack.at(-1)!.level >= heading.level) stack.pop();
    const parent = stack.at(-1);
    if (parent) parent.children.push(heading);
    else roots.push(heading);
    stack.push(heading);
  }
  return roots;
}

export function parseMarkdown(source: string): { html: string; headings: DocumentHeading[] } {
  const env = {};
  const tokens = markdown.parse(source, env);
  const slugs = new Map<string, number>();
  const flat: DocumentHeading[] = [];
  for (let index = 0; index < tokens.length; index += 1) {
    const token = tokens[index];
    if (token.type !== "heading_open") continue;
    const inline = tokens[index + 1];
    const text = inline ? textFromInline(inline) : "";
    const base = slugBase(text);
    const duplicate = slugs.get(base) ?? 0;
    slugs.set(base, duplicate + 1);
    const slug = duplicate === 0 ? base : `${base}-${duplicate}`;
    token.attrSet("id", slug);
    const line = token.map?.[0] ?? 0;
    flat.push({
      level: Number(token.tag.slice(1)),
      text,
      slug,
      line: line + 1,
      offset: lineOffset(source, line),
      children: [],
    });
  }
  return {
    html: markdown.renderer.render(tokens, markdown.options, env),
    headings: nestHeadings(flat),
  };
}

export function parseHtmlHeadings(source: string): DocumentHeading[] {
  if (typeof DOMParser === "undefined") return [];
  const document = new DOMParser().parseFromString(source, "text/html");
  const slugs = new Map<string, number>();
  const flat: DocumentHeading[] = [];
  let searchOffset = 0;
  for (const heading of document.querySelectorAll("h1,h2,h3,h4,h5,h6")) {
    const text = heading.textContent?.trim() ?? "";
    const base = heading.id || slugBase(text);
    const duplicate = slugs.get(base) ?? 0;
    slugs.set(base, duplicate + 1);
    const slug = duplicate === 0 ? base : `${base}-${duplicate}`;
    const search = new RegExp(`<h${heading.tagName.slice(1)}\\b`, "i");
    const match = search.exec(source.slice(searchOffset));
    const offset = match ? searchOffset + match.index : searchOffset;
    searchOffset = offset + 1;
    flat.push({
      level: Number(heading.tagName.slice(1)),
      text,
      slug,
      offset,
      line: source.slice(0, offset).split("\n").length,
      children: [],
    });
  }
  return nestHeadings(flat);
}
