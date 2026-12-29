import { useResource, UiSize } from "bevy-react";
import { Responsiveness } from "../theme";

export function useIsMobile(): boolean {
  const [width] = useResource(UiSize);
  return width < Responsiveness.desktop;
}
