import React from "react";
import { AbsoluteFill, Easing, interpolate, staticFile, useCurrentFrame } from "remotion";
import { Video } from "@remotion/media";
import { PerWordCrossfade } from "@/components/remocn/per-word-crossfade";
import { BRAND, DISPLAY_FONT, HalcyonMark } from "../theme";

export const HookScene: React.FC = () => {
  const frame = useCurrentFrame();

  return (
    <AbsoluteFill style={{ background: BRAND.bg, overflow: "hidden" }}>
      <Video
        src={staticFile("clips/fog.mp4")}
        muted
        objectFit="cover"
        style={{
          width: "100%",
          height: "100%",
          opacity: interpolate(frame, [0, 48, 220, 260], [0.0, 0.42, 0.46, 0.3], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
          }),
          scale: interpolate(frame, [0, 260], [1.02, 1.07], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
          }),
        }}
      />
      <AbsoluteFill
        style={{
          background:
            "radial-gradient(ellipse at 50% 50%, rgba(11,26,43,0.42) 0%, rgba(11,26,43,0.82) 100%)",
        }}
      />
      <AbsoluteFill
        style={{
          alignItems: "center",
          justifyContent: "center",
          ["--font-geist-sans" as string]: DISPLAY_FONT,
        }}
      >
        <PerWordCrossfade
          fromText="Weather apps are walls of numbers."
          toText="Yours should feel alive."
          fontSize={58}
          fontWeight={500}
          color={BRAND.ink}
          timing={{
            "out:0": { start: 42 },
            "out:1": { start: 43 },
            "out:2": { start: 44 },
            "out:3": { start: 45 },
            "out:4": { start: 46 },
            "out:5": { start: 47 },
            "in:0": { start: 57 },
            "in:1": { start: 59 },
            "in:2": { start: 61 },
            "in:3": { start: 63 },
          }}
        />
      </AbsoluteFill>
      <div
        style={{
          position: "absolute",
          bottom: 42,
          left: 0,
          right: 0,
          display: "flex",
          justifyContent: "center",
          alignItems: "center",
          gap: 10,
          opacity: interpolate(frame, [20, 60, 210, 250], [0, 0.72, 0.72, 0], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
            easing: Easing.bezier(0.16, 1, 0.3, 1),
          }),
        }}
      >
        <HalcyonMark size={18} color={BRAND.accent} />
        <span
          style={{
            fontFamily: DISPLAY_FONT,
            fontSize: 15,
            color: BRAND.muted,
            letterSpacing: "0.02em",
          }}
        >
          Halcyon Weather
        </span>
      </div>
    </AbsoluteFill>
  );
};
