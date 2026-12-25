import React from "react";
import { AbsoluteFill, Easing, interpolate, useCurrentFrame } from "remotion";
import { TerminalSimulator } from "@/components/remocn/terminal-simulator";
import { BRAND, DISPLAY_FONT, MONO_FONT } from "../theme";

export const CliScene: React.FC = () => {
  const frame = useCurrentFrame();
  const chromeIn = interpolate(frame, [0, 32], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
    easing: Easing.bezier(0.16, 1, 0.3, 1),
  });

  return (
    <AbsoluteFill
      style={{
        background: BRAND.bg,
        overflow: "hidden",
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      {/* Subtle top heading */}
      <div
        style={{
          position: "absolute",
          top: 50,
          left: 0,
          right: 0,
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          gap: 8,
          opacity: chromeIn,
          translate: `0px ${interpolate(chromeIn, [0, 1], [12, 0])}px`,
        }}
      >
        <div
          style={{
            fontFamily: DISPLAY_FONT,
            fontSize: 34,
            fontWeight: 500,
            color: BRAND.ink,
            letterSpacing: "-0.02em",
          }}
        >
          Lightweight desktop app.{" "}
          <span style={{ color: BRAND.accent }}>Also a CLI.</span>
        </div>
      </div>

      {/* Centered terminal window */}
      <div
        style={{
          position: "absolute",
          inset: 0,
          top: 30,
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
        }}
      >
        <TerminalSimulator
          title="halcyon-weather — bash"
          prompt="$"
          background="#07121E"
          chromeColor="#0F2438"
          fontSize={14}
          charsPerFrame={2.8}
          chunkSize={4}
          lines={[
            { text: "halcyon-app --print London", type: "command", delay: 4 },
            {
              text: "London: 13° Partly cloudy · H 14° L 12°",
              type: "success",
              delay: 8,
            },
            {
              text: "curl -sL https://github.com/VJ-2303/halcyon-weather/raw/master/get.sh | bash",
              type: "command",
              delay: 10,
            },
            {
              text: "Installing Halcyon Weather v1.0.0 to ~/.local ...",
              type: "log",
              delay: 6,
            },
            {
              text: "✓ Installed binary, desktop entry & icon (no sudo)",
              type: "success",
              delay: 8,
            },
            {
              text: "Windows: irm https://github.com/VJ-2303/halcyon-weather/raw/master/get.ps1 | iex",
              type: "log",
              delay: 8,
            },
          ]}
        />
      </div>

      {/* Quiet platform metadata footer */}
      <div
        style={{
          position: "absolute",
          bottom: 42,
          left: 0,
          right: 0,
          display: "flex",
          justifyContent: "center",
          gap: 28,
          fontFamily: MONO_FONT,
          fontSize: 13,
          color: BRAND.muted,
          opacity: interpolate(frame, [28, 60], [0, 1], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
          }),
        }}
      >
        <span>Rust + GPUI native binary</span>
        <span style={{ opacity: 0.4 }}>·</span>
        <span>Linux (Wayland / X11)</span>
        <span style={{ opacity: 0.4 }}>·</span>
        <span>Windows 10 / 11</span>
        <span style={{ opacity: 0.4 }}>·</span>
        <span>No Electron</span>
      </div>
    </AbsoluteFill>
  );
};
