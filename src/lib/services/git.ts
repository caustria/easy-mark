import { invoke } from "@tauri-apps/api/core";
import type {
  GitFileVersions,
  GitOperationResult,
  GitStatusResponse,
} from "$lib/types/git";

export interface GitService {
  status(rootId: string): Promise<GitStatusResponse>;
  stage(rootId: string, relativePaths: string[]): Promise<GitOperationResult>;
  unstage(rootId: string, relativePaths: string[]): Promise<GitOperationResult>;
  commit(rootId: string, message: string, amend?: boolean): Promise<GitOperationResult>;
  discard(rootId: string, relativePaths: string[]): Promise<GitOperationResult>;
  init(rootId: string): Promise<GitOperationResult>;
  checkoutBranch(rootId: string, branch: string, create: boolean): Promise<GitOperationResult>;
  fetch(rootId: string): Promise<GitOperationResult>;
  pull(rootId: string): Promise<GitOperationResult>;
  push(rootId: string): Promise<GitOperationResult>;
  diff(rootId: string, relativePath: string): Promise<string>;
  fileVersions(
    rootId: string,
    relativePath: string,
    headRelativePath?: string,
  ): Promise<GitFileVersions>;
}

export const gitService: GitService = {
  status(rootId) {
    return invoke("git_status", { rootId });
  },
  stage(rootId, relativePaths) {
    return invoke("git_stage", { rootId, relativePaths });
  },
  unstage(rootId, relativePaths) {
    return invoke("git_unstage", { rootId, relativePaths });
  },
  commit(rootId, message, amend = false) {
    return invoke("git_commit", { rootId, message, amend });
  },
  discard(rootId, relativePaths) {
    return invoke("git_discard", { rootId, relativePaths });
  },
  init(rootId) {
    return invoke("git_init", { rootId });
  },
  checkoutBranch(rootId, branch, create) {
    return invoke("git_checkout_branch", { rootId, branch, create });
  },
  fetch(rootId) {
    return invoke("git_fetch", { rootId });
  },
  pull(rootId) {
    return invoke("git_pull", { rootId });
  },
  push(rootId) {
    return invoke("git_push", { rootId });
  },
  diff(rootId, relativePath) {
    return invoke("git_diff", { rootId, relativePath });
  },
  fileVersions(rootId, relativePath, headRelativePath) {
    return invoke("git_file_versions", { rootId, relativePath, headRelativePath });
  },
};
