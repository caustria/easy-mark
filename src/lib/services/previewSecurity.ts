import DOMPurify from "dompurify";

const activeHtmlSelector =
  "script,iframe,object,embed,form,base,video,audio,source,track";

export const isolatedPreviewCsp =
  "default-src 'none'; script-src 'none'; object-src 'none'; frame-src 'none'; img-src data: https: http:; style-src 'unsafe-inline' data: https: http:; font-src data: https: http:; media-src 'none'; connect-src 'none'; base-uri 'none'; form-action 'none';";

export function sanitizeMarkdownForShell(html: string): string {
  const clean = DOMPurify.sanitize(html, {
    USE_PROFILES: { html: true },
    FORBID_TAGS: ["style", "script", "iframe", "object", "embed", "form"],
    FORBID_ATTR: ["style"],
  });
  const template = document.createElement("template");
  template.innerHTML = clean;
  for (const image of template.content.querySelectorAll<HTMLImageElement>("img")) {
    const source = image.getAttribute("src") ?? "";
    image.removeAttribute("src");
    image.removeAttribute("srcset");
    image.setAttribute("data-preview-src", source);
  }
  for (const anchor of template.content.querySelectorAll<HTMLAnchorElement>("a")) {
    anchor.removeAttribute("ping");
  }
  return template.innerHTML;
}

export function prepareHtmlPreview(source: string): Document {
  const parsed = new DOMParser().parseFromString(source, "text/html");
  for (const element of parsed.querySelectorAll(activeHtmlSelector)) {
    element.remove();
  }
  for (const meta of parsed.querySelectorAll<HTMLMetaElement>("meta[http-equiv]")) {
    meta.remove();
  }
  for (const link of parsed.querySelectorAll<HTMLLinkElement>("link")) {
    if (link.rel.toLowerCase() !== "stylesheet") link.remove();
  }
  for (const element of parsed.querySelectorAll<HTMLElement>("*")) {
    for (const attribute of [...element.attributes]) {
      if (attribute.name.toLowerCase().startsWith("on")) {
        element.removeAttribute(attribute.name);
      }
    }
  }
  for (const anchor of parsed.querySelectorAll<HTMLAnchorElement>("a[href]")) {
    anchor.removeAttribute("href");
    anchor.removeAttribute("ping");
  }
  return parsed;
}

export function finalizeHtmlPreview(parsed: Document): string {
  const clean = DOMPurify.sanitize(parsed.documentElement.outerHTML, {
    WHOLE_DOCUMENT: true,
    ADD_TAGS: ["link"],
    ADD_ATTR: ["rel"],
    FORBID_TAGS: ["script", "iframe", "object", "embed", "form"],
    FORBID_ATTR: ["srcdoc"],
  });
  const csp = `<meta http-equiv="Content-Security-Policy" content="${isolatedPreviewCsp}">`;
  return clean.replace(/<head([^>]*)>/i, `<head$1>${csp}`);
}
