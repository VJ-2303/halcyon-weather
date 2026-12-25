import React from "react";
import { AbsoluteFill, Easing, interpolate, useCurrentFrame } from "remotion";
import { FirstLight } from "@/components/remocn/first-light";
import { BRAND, DISPLAY_FONT, HalcyonMark } from "../theme";

export const BrandRevealScene: React.FC = () => {
  const frame = useCurrentFrame();

  // Gentle rising sun icon seated cleanly above the FirstLight wordmark.
  const iconOpacity = interpolate(frame, [24, 72], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
    easing: Easing.bezier(0.16, 1, 0.3, 1),
  });
  const iconY = interpolate(frame, [24, 88], [26, 0], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
    easing: Easing.bezier(0.16, 1, 0.3, 1),
  });

  return (
    <AbsoluteFill style={{ background: BRAND.bg, overflow: "hidden" }}>
      <FirstLight
        name="Halcyon Weather"
        tagline="Your weather, as a small living pixel-art world."
        fontFamily={DISPLAY_FONT}
        accent={BRAND.accent}
        ink={BRAND.ink}
        background={BRAND.bg}
        theme="dark"
        rise={52}
        ticks
      />
      <div
        style={{
          position: "absolute",
          top: 138,
          left: 0,
          right: 0,
          display: "flex",
          justifyContent: "center",
          pointerEvents: "none",
          opacity: iconOpacity,
          translate: `0px ${iconY}px`,
        }}
      >
        <HalcyonMark size={64} color={BRAND.accent} />
      </div>
    </AbsoluteFill>
  );
};
