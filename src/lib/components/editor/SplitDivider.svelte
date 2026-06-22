<script lang="ts">
  import type { SplitOrientation } from "$lib/types/settings";

  export let orientation: SplitOrientation;
  export let value: number;
  export let onResize: (ratio: number) => void;
  export let onCommit: (ratio: number) => void;

  const clamp = (ratio: number) => Math.max(25, Math.min(75, ratio));

  function pointerDown(event: PointerEvent) {
    event.preventDefault();
    const handle = event.currentTarget as HTMLElement;
    const surface = handle.parentElement;
    if (!surface) return;
    // Capture the pointer so drags that pass over the preview iframe or editor
    // keep delivering move events to the divider instead of being swallowed.
    handle.setPointerCapture(event.pointerId);

    function ratioAt(pointer: PointerEvent) {
      const bounds = surface!.getBoundingClientRect();
      return clamp(
        orientation === "vertical"
          ? ((pointer.clientX - bounds.left) / bounds.width) * 100
          : ((pointer.clientY - bounds.top) / bounds.height) * 100,
      );
    }

    function move(moveEvent: PointerEvent) {
      onResize(ratioAt(moveEvent));
    }

    function stop(upEvent: PointerEvent) {
      const ratio = ratioAt(upEvent);
      onResize(ratio);
      onCommit(ratio);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    }

    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  }

  function keyDown(event: KeyboardEvent) {
    const decrease = orientation === "vertical" ? "ArrowLeft" : "ArrowUp";
    const increase = orientation === "vertical" ? "ArrowRight" : "ArrowDown";
    if (event.key !== decrease && event.key !== increase) return;
    event.preventDefault();
    const ratio = clamp(value + (event.key === increase ? 2 : -2));
    onResize(ratio);
    onCommit(ratio);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
<div
  class:horizontal={orientation === "horizontal"}
  class="editor-split-divider"
  role="separator"
  tabindex="0"
  aria-label="Resize source and preview panes"
  aria-orientation={orientation === "vertical" ? "vertical" : "horizontal"}
  aria-valuemin="25"
  aria-valuemax="75"
  aria-valuenow={Math.round(value)}
  onpointerdown={pointerDown}
  onkeydown={keyDown}
></div>
