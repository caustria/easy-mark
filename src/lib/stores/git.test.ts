import { describe, expect, it, vi } from "vitest";
import type { GitService } from "$lib/services/git";
import type { GitFileStatus, GitRepositoryStatus } from "$lib/types/git";
import { createGitStore, type GitState } from "./git";

const file: GitFileStatus = {
  relativePath: "notes.md",
  indexStatus: "modified",
  worktreeStatus: "unmodified",
};

const repository: GitRepositoryStatus = {
  id: "repo",
  rootId: "root",
  repositoryRoot: "C:/workspace",
  branch: "main",
  head: "abc123",
  files: [file],
};

function serviceMock(): GitService {
  const operation = vi.fn(async () => ({ message: "Done", changedPaths: [] }));
  return {
    status: vi.fn(async () => ({ gitAvailable: true, repository })),
    stage: operation,
    unstage: operation,
    commit: operation,
    discard: operation,
    init: operation,
    checkoutBranch: operation,
    fetch: operation,
    pull: operation,
    push: operation,
    diff: vi.fn(async () => ""),
    fileVersions: vi.fn(async () => ({
      relativePath: file.relativePath,
      head: "before",
      index: "after",
      worktree: "after",
    })),
  };
}

async function readyStore(service = serviceMock()) {
  const store = createGitStore(service);
  let state: GitState;
  store.subscribe((value) => (state = value));
  store.setRoot("root");
  await vi.waitFor(() => expect(state.repository).toEqual(repository));
  return { service, store, state: () => state };
}

describe("Git store feedback", () => {
  it("surfaces every mutating operation failure and clears the busy state", async () => {
    const { service, store, state } = await readyStore();
    const cases = [
      {
        mock: service.stage,
        run: () => store.stage(["notes.md"]),
        context: "Could not stage Git changes",
      },
      {
        mock: service.unstage,
        run: () => store.unstage(["notes.md"]),
        context: "Could not unstage Git changes",
      },
      {
        mock: service.commit,
        run: () => store.commit("message"),
        context: "Could not commit Git changes",
      },
      {
        mock: service.discard,
        run: () => store.discard(["notes.md"]),
        context: "Could not discard Git changes",
      },
      {
        mock: service.init,
        run: () => store.init(),
        context: "Could not initialize the Git repository",
      },
      {
        mock: service.checkoutBranch,
        run: () => store.checkoutBranch("topic", false),
        context: "Could not switch Git branches",
      },
      {
        mock: service.checkoutBranch,
        run: () => store.checkoutBranch("topic", true),
        context: "Could not create the Git branch",
      },
      {
        mock: service.fetch,
        run: () => store.fetch(),
        context: "Could not fetch from the Git remote",
      },
      {
        mock: service.pull,
        run: () => store.pull(),
        context: "Could not pull from the Git remote",
      },
      {
        mock: service.push,
        run: () => store.push(),
        context: "Could not push to the Git remote",
      },
    ];

    for (const testCase of cases) {
      vi.mocked(testCase.mock).mockRejectedValueOnce(new Error("failure detail"));
      expect(await testCase.run()).toBeNull();
      expect(state().error).toBe(`${testCase.context}: failure detail`);
      expect(state().loading).toBe(false);
    }
  });

  it("reports status-response, status-throw, and comparison-refresh failures", async () => {
    const { service, store, state } = await readyStore();

    vi.mocked(service.status).mockResolvedValueOnce({
      gitAvailable: true,
      repository,
      error: "status response failed",
    });
    await store.refresh({ silent: true });
    expect(state().error).toBe("Could not refresh Git status: status response failed");
    expect(state().loading).toBe(false);

    vi.mocked(service.status).mockRejectedValueOnce(new Error("status invoke failed"));
    await store.refresh({ silent: true });
    expect(state().error).toBe("Could not refresh Git status: status invoke failed");
    expect(state().loading).toBe(false);

    await store.showDiff(file);
    vi.mocked(service.fileVersions).mockRejectedValueOnce(new Error("comparison refresh failed"));
    await store.refresh({ silent: true });
    expect(state().error).toBe(
      "Could not refresh the selected Git comparison: comparison refresh failed",
    );
    expect(state().loading).toBe(false);
  });

  it("reports an explicitly requested comparison failure", async () => {
    const { service, store, state } = await readyStore();
    vi.mocked(service.fileVersions).mockRejectedValueOnce(new Error("comparison failed"));

    await store.showDiff(file);

    expect(state().error).toBe("Could not load the Git comparison: comparison failed");
    expect(state().diffLoading).toBe(false);
  });
});
