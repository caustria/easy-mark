<script lang="ts">
  import { maxPanelSize, minPanelSize, type DockEdge } from "$lib/types/layout";

  export let edge: DockEdge;
  export let value: number;
  export let onResize: (size: number) => void;

  const horizontal = edge === "top" || edge === "bottom";

  function adjustedSize(clientX: number, clientY: number, start: number, initial: number) {
    const pointer = horizontal ? clientY : clientX;
    const direction = edge === "right" || edge === "bottom" ? -1 : 1;
    return initial + (pointer - start) * direction;
  }

  function pointerDown(event: PointerEvent) {
    event.preventDefault();
    const start = horizontal ? event.clientY : event.clientX;
    const initial = value;

    function move(moveEvent: PointerEvent) {
      onResize(adjustedSize(moveEvent.clientX, moveEvent.clientY, start, initial));
    }

    function stop() {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    }

    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  }

  function keyDown(event: KeyboardEvent) {
    const decrement = edge === "left" ? "ArrowLeft" : edge === "right" ? "ArrowRight" : edge === "top" ? "ArrowUp" : "ArrowDown";
    const increment = edge === "left" ? "ArrowRight" : edge === "right" ? "ArrowLeft" : edge === "top" ? "ArrowDown" : "ArrowUp";
    const step = event.shiftKey ? 40 : 10;
    if (event.key === decrement) {
      event.preventDefault();
      onResize(value - step);
    } else if (event.key === increment) {
      event.preventDefault();
      onResize(value + step);
    } else if (event.key === "Home") {
      event.preventDefault();
      onResize(minPanelSize);
    } else if (event.key === "End") {
      event.preventDefault();
      onResize(maxPanelSize);
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions -->
<div
  class={`dock-splitter splitter-${edge}`}
  role="separator"
  tabindex="0"
  aria-label={`Resize ${edge} dock`}
  aria-orientation={horizontal ? "horizontal" : "vertical"}
  aria-valuemin={minPanelSize}
  aria-valuemax={maxPanelSize}
  aria-valuenow={Math.round(value)}
  onpointerdown={pointerDown}
  onkeydown={keyDown}
></div>
