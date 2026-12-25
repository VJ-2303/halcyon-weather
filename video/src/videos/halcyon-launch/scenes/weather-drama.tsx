import React from "react";
import {
  AbsoluteFill,
  Easing,
  interpolate,
  Sequence,
  staticFile,
  useCurrentFrame,
} from "remotion";
import { Video } from "@remotion/media";
import { BRAND, MONO_FONT } from "../theme";

const WeatherBadge: React.FC<{
  city: string;
  time: string;
  condition: string;
  temp: string;
}> = ({ city, time, condition, temp }) => (
  <>
    <div
      style={{
        position: "absolute",
        top: 34,
        left: 44,
        fontFamily: MONO_FONT,
        color: BRAND.accent,
        textShadow: "0 2px 12px rgba(0,0,0,0.5)",
        display: "flex",
        flexDirection: "column",
        gap: 6,
      }}
    >
      <div style={{ fontSize: 30, fontWeight: 500, letterSpacing: "-0.02em" }}>
        {city} · {time}
      </div>
      <div style={{ fontSize: 19, color: "rgba(245, 235, 196, 0.88)" }}>
        {condition}
      </div>
    </div>
    <div
      style={{
        position: "absolute",
        top: 28,
        right: 44,
        fontFamily: MONO_FONT,
        fontSize: 56,
        fontWeight: 500,
        color: BRAND.accent,
        textShadow: "0 2px 12px rgba(0,0,0,0.5)",
      }}
    >
      {temp}
    </div>
  </>
);

export const WeatherDramaScene: React.FC = () => {
  const frame = useCurrentFrame();
  // Storm plays 0..216f (3.6s, capturing both bolts at 0.70s & 2.40s).
  // Snow crossfades in softly over 18f starting at 204f..222f and plays to 384f.
  const snowOpacity = interpolate(frame, [202, 226], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
    easing: Easing.bezier(0.33, 0, 0.2, 1),
  });
  const tagOpacity = interpolate(frame, [16, 42, 344, 376], [0, 1, 1, 0], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });

  return (
    <AbsoluteFill style={{ background: BRAND.bg, overflow: "hidden" }}>
      <Sequence durationInFrames={236}>
        <Video
          src={staticFile("clips/storm.mp4")}
          muted
          objectFit="cover"
          style={{ width: "100%", height: "100%" }}
        />
        <div
          style={{
            position: "absolute",
            inset: 0,
            background:
              "linear-gradient(180deg, rgba(11,26,43,0.34) 0%, rgba(11,26,43,0) 28%, rgba(11,26,43,0.28) 100%)",
          }}
        />
        <WeatherBadge
          city="Singapore"
          time="02:00"
          condition="Thunderstorm · Live lightning"
          temp="21°"
        />
      </Sequence>

      <Sequence from={202} durationInFrames={182}>
        <AbsoluteFill style={{ opacity: snowOpacity }}>
          <Video
            src={staticFile("clips/snow.mp4")}
            muted
            objectFit="cover"
            style={{ width: "100%", height: "100%" }}
          />
          <div
            style={{
              position: "absolute",
              inset: 0,
              background:
                "linear-gradient(180deg, rgba(11,26,43,0.32) 0%, rgba(11,26,43,0) 28%, rgba(11,26,43,0.25) 100%)",
            }}
          />
          <WeatherBadge
            city="Reykjavik"
            time="17:36"
            condition="Snowfall · Winter dusk"
            temp="-2°"
          />
        </AbsoluteFill>
      </Sequence>

      <div
        style={{
          position: "absolute",
          right: 40,
          bottom: 30,
          opacity: tagOpacity,
          fontFamily: MONO_FONT,
          fontSize: 14,
          color: BRAND.accent,
          background: "rgba(11, 26, 43, 0.72)",
          border: `1px solid ${BRAND.hairline}`,
          borderRadius: 999,
          padding: "7px 16px",
          backdropFilter: "blur(8px)",
        }}
      >
        Rain, snow, fog &amp; lightning — rendered live
      </div>
    </AbsoluteFill>
  );
};
