export function resolveWorkspaceRelative(
  documentPath: string,
  target: string,
): { relativePath: string; anchor: string } | null {
  if (!target || target.startsWith("#")) {
    return { relativePath: documentPath, anchor: target.slice(1) };
  }
  let decoded: string;
  try {
    decoded = decodeURIComponent(target);
  } catch {
    return null;
  }
  if (
    decoded.startsWith("/") ||
    decoded.startsWith("\\") ||
    /^[a-z][a-z0-9+.-]*:/i.test(decoded) ||
    decoded.startsWith("//")
  ) {
    return null;
  }
  const [pathPart, anchor = ""] = decoded.split("#", 2);
  const parent = documentPath.includes("/")
    ? documentPath.slice(0, documentPath.lastIndexOf("/"))
    : "";
  const segments = `${parent}/${pathPart}`.split("/");
  const normalized: string[] = [];
  for (const segment of segments) {
    if (!segment || segment === ".") continue;
    if (segment === "..") {
      if (!normalized.length) return null;
      normalized.pop();
    } else {
      normalized.push(segment);
    }
  }
  return { relativePath: normalized.join("/"), anchor };
}

export function isExternalUrl(target: string): boolean {
  return /^(https?|mailto):/i.test(target);
}

/** A remote subresource URL (http/https) as opposed to a local file path. */
export function isRemoteAsset(target: string): boolean {
  return /^https?:\/\//i.test(target);
}
