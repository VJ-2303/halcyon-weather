import { loadFont as loadSpaceGrotesk } from "@remotion/google-fonts/SpaceGrotesk";
import { loadFont as loadJetBrainsMono } from "@remotion/google-fonts/JetBrainsMono";
import React from "react";

export const { fontFamily: DISPLAY_FONT } = loadSpaceGrotesk("normal", {
  weights: ["400", "500", "600", "700"],
  subsets: ["latin"],
});

export const { fontFamily: MONO_FONT } = loadJetBrainsMono("normal", {
  weights: ["400", "500", "600"],
  subsets: ["latin"],
});

export const BRAND = {
  bg: "#0B1A2B",
  surface: "#0F2438",
  chrome: "#132B42",
  accent: "#F5EBC4",
  ink: "#F4F6FA",
  muted: "rgba(244, 246, 250, 0.64)",
  hairline: "rgba(245, 235, 196, 0.16)",
} as const;

export const HALCYON_ICON_PATHS = [
  "M3.01 11.6A9 9 0 0 1 20.99 11.6Z",
  "M3.11 13.4H20.89A9 9 0 0 1 19.96 16.2H4.04A9 9 0 0 1 3.11 13.4Z",
  "M5.29 18H18.71A9 9 0 0 1 5.29 18Z",
] as const;

export const HalcyonMark: React.FC<{
  size?: number;
  color?: string;
  style?: React.CSSProperties;
}> = ({ size = 40, color = BRAND.accent, style }) => (
  <svg
    viewBox="0 0 24 24"
    width={size}
    height={size}
    fill="none"
    style={{ display: "block", flexShrink: 0, ...style }}
    aria-hidden="true"
  >
    {HALCYON_ICON_PATHS.map((d, i) => (
      <path key={i} fill={color} d={d} />
    ))}
  </svg>
);
