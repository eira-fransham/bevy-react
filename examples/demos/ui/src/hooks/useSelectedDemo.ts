import { trigger, useResource } from "bevy-react";
import { OpenPage, Page } from "@/bevy";
import { DEMOS, demoFromUrl, findDemo, type DemoItem } from "@/demos";

/** The demo that is open. */
export function useSelectedDemo(): DemoItem {
  const page = useResource(Page);
  return (
    findDemo(DEMOS, (demo) => demo.label === page) ?? demoFromUrl() ?? DEMOS[0]
  );
}

export function openDemo(demo: DemoItem) {
  trigger(OpenPage, demo.label);
}
