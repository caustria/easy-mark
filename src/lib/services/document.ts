import { invoke } from "@tauri-apps/api/core";
import type { OpenDocument, WriteDocumentRequest } from "$lib/types/document";

export interface DocumentService {
  read(rootId: string, relativePath: string): Promise<OpenDocument>;
  readAsText(rootId: string, relativePath: string): Promise<OpenDocument>;
  write(request: WriteDocumentRequest): Promise<string>;
  readAsset(rootId: string, relativePath: string): Promise<string>;
  readPreviewImage(rootId: string, documentRelativePath: string, target: string): Promise<string>;
  openExternal(rootId: string, relativePath: string): Promise<void>;
}

export const documentService: DocumentService = {
  read(rootId, relativePath) {
    return invoke("read_document", { rootId, relativePath });
  },
  readAsText(rootId, relativePath) {
    return invoke("read_document_as_text", { rootId, relativePath });
  },
  write(request) {
    return invoke("write_document", request);
  },
  readAsset(rootId, relativePath) {
    return invoke("read_workspace_asset", { rootId, relativePath });
  },
  readPreviewImage(rootId, documentRelativePath, target) {
    return invoke("read_preview_image", { rootId, documentRelativePath, target });
  },
  openExternal(rootId, relativePath) {
    return invoke("open_document_external", { rootId, relativePath });
  },
};
