declare module "markdown-it-task-lists" {
  import type MarkdownIt from "markdown-it";
  const plugin: MarkdownIt.PluginSimple | MarkdownIt.PluginWithOptions<{
    enabled?: boolean;
    label?: boolean;
    labelAfter?: boolean;
  }>;
  export default plugin;
}

interface WindowEventMap {
  "easy-mark-find": Event;
  "easy-mark-before-view-change": Event;
  "easy-mark-next-change": Event;
  "easy-mark-prev-change": Event;
}
