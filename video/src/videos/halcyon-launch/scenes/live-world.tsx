import React from "react";
import {
  AbsoluteFill,
  Easing,
  interpolate,
  staticFile,
  useCurrentFrame,
} from "remotion";
import { Video } from "@remotion/media";
import metaData from "../timelapse-meta.json";
import { BRAND, MONO_FONT } from "../theme";

type MetaEntry = {
  h: number;
  hourLabel: string;
  condition: string;
  temp: number;
  bg: [number, number, number];
  ink: [number, number, number];
  muted: [number, number, number];
};

const META = metaData as MetaEntry[];

const rgbCss = (c: [number, number, number], a = 1) =>
  `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${a})`;

const ScrubBar: React.FC<{ progress: number; ink: string; muted: string }> = ({
  progress,
  ink,
  muted,
}) => {
  const stops = ["6 am", "9 am", "Noon", "3 pm", "6 pm", "9 pm"];
  return (
    <div
      style={{
        position: "absolute",
        left: 56,
        right: 56,
        bottom: 24,
        display: "flex",
        flexDirection: "column",
        gap: 10,
      }}
    >
      <div
        style={{
          position: "relative",
          height: 2,
          borderRadius: 2,
          background: "rgba(255, 255, 255, 0.16)",
        }}
      >
        <div
          style={{
            position: "absolute",
            left: 0,
            top: 0,
            bottom: 0,
            width: `${(progress * 100).toFixed(2)}%`,
            background: ink,
            borderRadius: 2,
          }}
        />
        <div
          style={{
            position: "absolute",
            top: "50%",
            left: `${(progress * 100).toFixed(2)}%`,
            width: 12,
            height: 12,
            borderRadius: "50%",
            background: BRAND.accent,
            border: "2px solid #0B1A2B",
            translate: "-50% -50%",
            boxShadow: "0 2px 8px rgba(0, 0, 0, 0.45)",
          }}
        />
      </div>
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          fontFamily: MONO_FONT,
          fontSize: 13,
          color: muted,
        }}
      >
        {stops.map((label) => (
          <span key={label}>{label}</span>
        ))}
      </div>
    </div>
  );
};

export const LiveWorldScene: React.FC = () => {
  const frame = useCurrentFrame();
  const idx = Math.max(0, Math.min(META.length - 1, Math.round(frame)));
  const entry = META[idx];
  const progress = Math.max(0, Math.min(1, idx / (META.length - 1)));
  const ink = rgbCss(entry.ink);

  // Subtle top vignette gradient during bright noon so HUD stays crisp and legible.
  const isBright = entry.h > 8.5 && entry.h < 17.5;
  const topScrim = isBright ? 0.28 : 0.14;
  const displayCondition =
    entry.h >= 17.4 && entry.h <= 19.35 ? "Sunset 6:36 pm" : entry.condition;

  const captionOpacity = interpolate(frame, [26, 56, 360, 405], [0, 1, 1, 0], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
    easing: Easing.bezier(0.16, 1, 0.3, 1),
  });

  return (
    <AbsoluteFill style={{ background: BRAND.bg, overflow: "hidden" }}>
      <Video
        src={staticFile("clips/timelapse.mp4")}
        muted
        objectFit="cover"
        style={{
          width: "100%",
          height: "100%",
        }}
      />

      {/* Soft top edge gradient for clean text legibility across sky shifts */}
      <div
        style={{
          position: "absolute",
          top: 0,
          left: 0,
          right: 0,
          height: 150,
          background: `linear-gradient(180deg, rgba(11,26,43,${topScrim}) 0%, rgba(11,26,43,0) 100%)`,
          pointerEvents: "none",
        }}
      />

      {/* Bottom dark gradient grounding the scrub strip */}
      <div
        style={{
          position: "absolute",
          bottom: 0,
          left: 0,
          right: 0,
          height: 142,
          background: `linear-gradient(0deg, ${rgbCss(entry.bg, 0.96)} 0%, ${rgbCss(entry.bg, 0.78)} 55%, ${rgbCss(entry.bg, 0)} 100%)`,
          pointerEvents: "none",
        }}
      />

      {/* Authentic Halcyon Weather top-left HUD */}
      <div
        style={{
          position: "absolute",
          top: 34,
          left: 44,
          fontFamily: MONO_FONT,
          color: ink,
          textShadow: "0 1px 10px rgba(0,0,0,0.28)",
          display: "flex",
          flexDirection: "column",
          gap: 6,
        }}
      >
        <div style={{ fontSize: 30, fontWeight: 500, letterSpacing: "-0.02em" }}>
          Los Angeles · {entry.hourLabel}
        </div>
        <div style={{ fontSize: 19, opacity: 0.92 }}>{displayCondition}</div>
      </div>

      {/* Authentic Halcyon Weather top-right temperature */}
      <div
        style={{
          position: "absolute",
          top: 28,
          right: 44,
          fontFamily: MONO_FONT,
          fontSize: 58,
          fontWeight: 500,
          color: ink,
          letterSpacing: "-0.03em",
          textShadow: "0 1px 10px rgba(0,0,0,0.28)",
        }}
      >
        {entry.temp}°
      </div>

      {/* Subtle centered cue right above the scrub bar */}
      <div
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 72,
          display: "flex",
          justifyContent: "center",
          opacity: captionOpacity,
          pointerEvents: "none",
        }}
      >
        <div
          style={{
            fontFamily: MONO_FONT,
            fontSize: 14,
            color: BRAND.accent,
            background: "rgba(11, 26, 43, 0.72)",
            border: `1px solid ${BRAND.hairline}`,
            borderRadius: 999,
            padding: "6px 16px",
            backdropFilter: "blur(8px)",
          }}
        >
          Drag or scroll to scrub through every hour
        </div>
      </div>

      <ScrubBar progress={progress} ink={ink} muted="rgba(244, 246, 250, 0.86)" />
    </AbsoluteFill>
  );
};
