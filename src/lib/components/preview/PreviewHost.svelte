<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { analysisStore, documentNavigation, editorCursorOffset } from "$lib/stores/analysis";
  import { documentsStore, type EditorDocument } from "$lib/stores/documents";
  import { workspaceStore } from "$lib/stores/workspace";
  import { documentService } from "$lib/services/document";
  import { maxPreviewSourceCharacters } from "$lib/services/documentAnalysis";
  import {
    finalizeHtmlPreview,
    prepareHtmlPreview,
    sanitizeMarkdownForShell,
  } from "$lib/services/previewSecurity";
  import { isDesktopRuntime } from "$lib/services/runtime";
  import { isExternalUrl, isRemoteAsset, resolveWorkspaceRelative } from "$lib/services/previewPaths";

  export let document: EditorDocument;
  export let onScrollRatio: (ratio: number) => void = () => {};

  let markdownHost: HTMLElement;
  let textHost: HTMLElement;
  let htmlPreviewUrl = "";
  let diagnostics: string[] = [];
  let renderingHtml = false;
  let renderGeneration = 0;
  let preservedScroll = new Map<string, number>();
  let suppressScrollSync = false;

  export function scrollToRatio(ratio: number) {
    const host = document.format === "text" ? textHost : markdownHost;
    if (!host) return;
    const target =
      Math.max(0, host.scrollHeight - host.clientHeight) *
      Math.max(0, Math.min(1, ratio));
    if (Math.abs(host.scrollTop - target) < 1) return;
    suppressScrollSync = true;
    host.scrollTop = target;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => (suppressScrollSync = false)),
    );
  }

  export function scrollRatio() {
    const host = document.format === "text" ? textHost : markdownHost;
    return host ? scrollRatioFor(host) : undefined;
  }

  function scrollRatioFor(host: HTMLElement) {
    const maximum = Math.max(1, host.scrollHeight - host.clientHeight);
    return host.scrollTop / maximum;
  }

  function flatHeadings(headings = $analysisStore.headings): typeof headings {
    return headings.flatMap((heading) => [heading, ...flatHeadings(heading.children)]);
  }

  function handleMarkdownScroll() {
    preservedScroll.set(document.id, markdownHost.scrollTop);
    if (!suppressScrollSync) onScrollRatio(scrollRatioFor(markdownHost));
    const headings = flatHeadings()
      .map((heading) => ({
        heading,
        element: markdownHost.querySelector<HTMLElement>(`#${CSS.escape(heading.slug)}`),
      }))
      .filter((entry) => entry.element && entry.element.offsetTop <= markdownHost.scrollTop + 40);
    const active = headings.at(-1)?.heading;
    if (active) editorCursorOffset.set(active.offset);
  }

  function handleTextScroll() {
    if (!suppressScrollSync) onScrollRatio(scrollRatioFor(textHost));
  }

  async function resolveMarkdownAssets() {
    await tick();
    if (!markdownHost || document.format === "html") return;
    const images = [...markdownHost.querySelectorAll<HTMLImageElement>("img[data-preview-src]")];
    for (const image of images) {
      const source = image.getAttribute("data-preview-src") ?? "";
      image.removeAttribute("data-preview-src");
      const resolved = resolveWorkspaceRelative(document.relativePath, source);
      try {
        if (resolved && resolved.relativePath !== document.relativePath) {
          image.src = await documentService.readAsset(document.rootId, resolved.relativePath);
          continue;
        }
        // Per §29, local images may resolve outside the workspace root. Remote
        // images are not loaded into the application shell DOM.
        if (source && !source.startsWith("#") && !isRemoteAsset(source)) {
          image.src = await documentService.readPreviewImage(
            document.rootId,
            document.relativePath,
            source,
          );
          continue;
        }
      } catch {
        // fall through to the blocked-resource marker
      }
      image.replaceWith(Object.assign(globalThis.document.createElement("span"), {
        className: "preview-blocked-resource",
        textContent: `[blocked image: ${source}]`,
      }));
    }
    markdownHost.scrollTop = preservedScroll.get(document.id) ?? markdownHost.scrollTop;
  }

  async function handleMarkdownClick(event: MouseEvent) {
    const anchor = (event.target as HTMLElement).closest<HTMLAnchorElement>("a[href]");
    if (!anchor) return;
    event.preventDefault();
    const href = anchor.getAttribute("href") ?? "";
    if (href.startsWith("#")) {
      markdownHost.querySelector<HTMLElement>(`#${CSS.escape(href.slice(1))}`)?.scrollIntoView();
      return;
    }
    if (isExternalUrl(href)) {
      if (window.confirm(`Open this external link?\n\n${href}`) && isDesktopRuntime()) {
        await openUrl(href);
      }
      return;
    }
    const resolved = resolveWorkspaceRelative(document.relativePath, href);
    if (!resolved) return;
    await documentsStore.open(document.rootId, resolved.relativePath);
    if (resolved.anchor) {
      documentNavigation.set({ offset: 0, slug: resolved.anchor, nonce: Date.now() });
    }
  }

  async function buildHtmlPreview() {
    const generation = ++renderGeneration;
    renderingHtml = true;
    diagnostics = [];
    try {
      const parsed = prepareHtmlPreview(document.text);
      const rootStyles = getComputedStyle(globalThis.document.documentElement);
      const themeStyle = parsed.createElement("style");
      themeStyle.textContent = `
        :root { color-scheme: ${globalThis.document.documentElement.style.colorScheme || "dark"}; }
        body {
          color: ${rootStyles.getPropertyValue("--em-text").trim()};
          background: ${rootStyles.getPropertyValue("--em-bg-editor").trim()};
          overflow-wrap: anywhere;
          word-break: break-word;
        }
        a { color: ${rootStyles.getPropertyValue("--em-accent-text").trim()}; }
        pre { max-width: 100%; overflow: auto; white-space: pre-wrap; }
        img, table { max-width: 100%; }
      `;
      parsed.head.append(themeStyle);
      const resources = [
        ...parsed.querySelectorAll<HTMLImageElement>("img[src]"),
        ...parsed.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"][href]'),
      ];
      const blocked = new Set<string>();
      for (const resource of resources) {
        const attribute = resource instanceof HTMLLinkElement ? "href" : "src";
        const target = resource.getAttribute(attribute) ?? "";
        // Per §29, the HTML preview may load remote subresources; keep the URL
        // and let the sandboxed iframe's CSP govern it.
        if (isRemoteAsset(target)) continue;
        const resolved = resolveWorkspaceRelative(document.relativePath, target);
        if (resolved && resolved.relativePath !== document.relativePath) {
          try {
            resource.setAttribute(
              attribute,
              await documentService.readAsset(document.rootId, resolved.relativePath),
            );
          } catch {
            blocked.add(target);
            resource.remove();
          }
          continue;
        }
        // Out-of-root local assets: images are allowed (§29); other local
        // assets such as stylesheets remain confined to the workspace root.
        if (resource instanceof HTMLImageElement && target && !target.startsWith("#")) {
          try {
            resource.setAttribute(
              "src",
              await documentService.readPreviewImage(document.rootId, document.relativePath, target),
            );
          } catch {
            blocked.add(target);
            resource.remove();
          }
          continue;
        }
        blocked.add(target);
        resource.remove();
      }
      // Per §29 the isolated HTML preview may load remote images, styles, and
      // fonts. A sandboxed blob document keeps those allowances out of the
      // application shell CSP; scripts and active content remain blocked.
      if (generation === renderGeneration) {
        if (htmlPreviewUrl) URL.revokeObjectURL(htmlPreviewUrl);
        const isolated = finalizeHtmlPreview(parsed);
        htmlPreviewUrl = URL.createObjectURL(new Blob([isolated], { type: "text/html" }));
        diagnostics = [...blocked].slice(0, 5).map((item) => `Blocked resource: ${item}`);
      }
    } catch (cause) {
      diagnostics = [cause instanceof Error ? cause.message : String(cause)];
    } finally {
      renderingHtml = false;
    }
  }

  async function openHtmlInBrowser() {
    if (!isDesktopRuntime()) return;
    await documentService.openExternal(document.rootId, document.relativePath);
  }

  onDestroy(() => {
    if (htmlPreviewUrl) URL.revokeObjectURL(htmlPreviewUrl);
  });
  onMount(() => {
    const refreshTheme = () => {
      if (document.format === "html") void buildHtmlPreview();
    };
    window.addEventListener("easy-mark-theme-change", refreshTheme);
    return () => window.removeEventListener("easy-mark-theme-change", refreshTheme);
  });

  $: if (
    document.format === "markdown" ||
    document.format === "mdx"
  ) {
    void $analysisStore.html;
    void resolveMarkdownAssets();
  }
  $: if (
    document.format === "html" &&
    document.text &&
    $workspaceStore.settings.theme &&
    $workspaceStore.settings.systemLightTheme &&
    $workspaceStore.settings.systemDarkTheme &&
    document.text.length <= maxPreviewSourceCharacters
  ) {
    void buildHtmlPreview();
  }
  $: if ($documentNavigation?.slug) {
    const slug = $documentNavigation.slug;
    if (document.format === "html") {
      // HTML stays isolated; source navigation remains authoritative.
    } else {
      void tick().then(() =>
        markdownHost?.querySelector<HTMLElement>(`#${CSS.escape(slug)}`)?.scrollIntoView(),
      );
    }
  }
</script>

<section class="preview-host" aria-label="Document preview">
  <header class="preview-toolbar">
    <span>{document.format === "html" ? "HTML Preview" : "Markdown Preview"}</span>
    {#if document.format === "html"}
      <button type="button" onclick={() => buildHtmlPreview()}>Reload</button>
      <button type="button" onclick={openHtmlInBrowser}>Open in Browser</button>
    {/if}
  </header>
  {#if $analysisStore.loading || renderingHtml}
    <p class="panel-empty">Rendering preview…</p>
  {:else if $analysisStore.error}
    <p class="error" role="alert">{$analysisStore.error}</p>
  {:else if document.format === "html"}
    <iframe
      class="html-preview-frame"
      title={`Preview of ${document.relativePath}`}
      sandbox=""
      src={htmlPreviewUrl}
    ></iframe>
  {:else if document.format === "markdown" || document.format === "mdx"}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions a11y_click_events_have_key_events -->
    <article
      class="markdown-preview"
      bind:this={markdownHost}
      onclick={handleMarkdownClick}
      onscroll={handleMarkdownScroll}
    >
      {@html sanitizeMarkdownForShell($analysisStore.html)}
    </article>
  {:else}
    <pre class="text-preview" bind:this={textHost} onscroll={handleTextScroll}>{document.text}</pre>
  {/if}
  {#if diagnostics.length}
    <div class="preview-diagnostics">
      {#each diagnostics as diagnostic}<div>{diagnostic}</div>{/each}
    </div>
  {/if}
</section>
