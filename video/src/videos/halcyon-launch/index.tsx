import { AbsoluteFill, staticFile } from "remotion";
import { Audio } from "@remotion/media";
import {
  TransitionSeries,
  linearTiming,
} from "@remotion/transitions";
import { ditherDissolve } from "@/components/remocn/dither-dissolve";
import { focusPull } from "@/components/remocn/focus-pull";
import { pushThrough } from "@/components/remocn/push-through";
import { ShardsToGrid } from "@/components/remocn/shards-to-grid";
import { ScreenshotTour } from "@/components/remocn/screenshot-tour";
import { FreeAsIn } from "@/components/remocn/free-as-in";
import { Introducing } from "@/components/remocn/introducing";
import { BRAND, DISPLAY_FONT, HalcyonMark } from "./theme";
import { HookScene } from "./scenes/hook";
import { BrandRevealScene } from "./scenes/brand-reveal";
import { LiveWorldScene } from "./scenes/live-world";
import { WeatherDramaScene } from "./scenes/weather-drama";
import { CliScene } from "./scenes/cli-scene";

// Storyboard totals: 1346f @30fps = 2692f @60fps (~44.87s)
// Sequences (60fps): 260, 272, 420, 384, 330, 370, 420, 288, 312
// Transitions (60fps): 48, 48, 44, 48, 40, 44, 48, 44 = 364
// 3056 - 364 = 2692
export const meta = {
  durationInFrames: 2692,
  fps: 60,
  height: 720,
  width: 1280,
};

const OCEAN_GROUND = {
  colors: ["#0B1A2B", "#14304B", "#1E4B6E", "#0A1624"],
};

export default function HalcyonLaunchVideo() {
  return (
    <AbsoluteFill
      style={{
        background: BRAND.bg,
        fontFamily: DISPLAY_FONT,
        ["--font-geist-sans" as string]: DISPLAY_FONT,
      }}
    >
      <Audio src={staticFile("audio/soundtrack.mp3")} volume={0.92} />

      <TransitionSeries>
        {/* 1. Hook — misty dawn backdrop + PerWordCrossfade (0f..260f) */}
        <TransitionSeries.Sequence durationInFrames={260}>
          <HookScene />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 48 })}
          presentation={ditherDissolve({
            colorBack: BRAND.bg,
            colorFront: BRAND.accent,
            shape: "simplex",
            speed: 1.4,
          })}
        />

        {/* 2. Brand Reveal — First Light sunrise horizon (212f..484f) */}
        <TransitionSeries.Sequence durationInFrames={272}>
          <BrandRevealScene />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 48 })}
          presentation={ditherDissolve({
            colorBack: BRAND.bg,
            colorFront: BRAND.accent,
            shape: "warp",
            speed: 1.2,
          })}
        />

        {/* 3. Living World Timelapse — 24h cycle from halcyon-print (436f..856f) */}
        <TransitionSeries.Sequence durationInFrames={420}>
          <LiveWorldScene />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 44 })}
          presentation={focusPull({ blur: 14 })}
        />

        {/* 4. Weather Drama — thunderstorm lightning + snowfall (812f..1196f) */}
        <TransitionSeries.Sequence durationInFrames={384}>
          <WeatherDramaScene />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 48 })}
          presentation={ditherDissolve({
            colorBack: BRAND.bg,
            colorFront: BRAND.accent,
            shape: "wave",
            speed: 1.3,
          })}
        />

        {/* 5. Five Real Cities — Shards to Grid (1148f..1478f) */}
        <TransitionSeries.Sequence durationInFrames={330}>
          <ShardsToGrid
            images={[
              staticFile("shots/losangeles.png"),
              staticFile("shots/newyork.png"),
              staticFile("shots/singapore.png"),
              staticFile("shots/dubai.png"),
              staticFile("shots/saravanampatti.png"),
            ]}
            title="Halcyon Weather"
            status="Live"
            headline="Every city. Every hour."
            labels={[
              "Los Angeles",
              "New York",
              "Singapore",
              "Dubai",
              "Saravanampatti",
            ]}
            ctaLabel="Free v1.0.0"
            theme="dark"
            accent={BRAND.accent}
            ink={BRAND.ink}
            fontFamily={DISPLAY_FONT}
            logo={<HalcyonMark size={16} color={BRAND.accent} />}
            blooms={OCEAN_GROUND.colors}
          />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 40 })}
          presentation={pushThrough({ zoom: 2.0, blur: 12 })}
        />

        {/* 6. Real App Tour — ScreenshotTour (1438f..1808f) */}
        <TransitionSeries.Sequence durationInFrames={370}>
          <ScreenshotTour
            src={staticFile("shots/losangeles.png")}
            screenshotWidth={1000}
            screenshotHeight={667}
            stops={[
              {
                x: 16,
                y: 12,
                width: 345,
                height: 102,
                label: "Live location, time & sky condition",
              },
              {
                x: 12,
                y: 556,
                width: 924,
                height: 102,
                label: "15-day strip — click any day to jump to 14:00",
              },
              {
                x: 940,
                y: 616,
                width: 52,
                height: 46,
                label: "One gear button — places, units & about",
              },
            ]}
            framesPerStop={42}
            dim={0.58}
            pullBack
            theme="dark"
            accent={BRAND.accent}
            ink={BRAND.ink}
            fontFamily={DISPLAY_FONT}
            groundParams={OCEAN_GROUND}
          />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 44 })}
          presentation={focusPull({ blur: 14 })}
        />

        {/* 7. Native Binary & CLI — TerminalSimulator (1764f..2184f) */}
        <TransitionSeries.Sequence durationInFrames={420}>
          <CliScene />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 48 })}
          presentation={ditherDissolve({
            colorBack: BRAND.bg,
            colorFront: BRAND.accent,
            shape: "dots",
            speed: 1.4,
          })}
        />

        {/* 8. Free & Open Source — FreeAsIn (2136f..2424f) */}
        <TransitionSeries.Sequence durationInFrames={288}>
          <FreeAsIn
            word="Free"
            glosses={[
              "to download.",
              "on Linux & Windows.",
              "GPL-3.0 open source.",
              "no account. no ads.",
            ]}
            accent={BRAND.accent}
            ink={BRAND.ink}
            background={BRAND.bg}
            fontFamily={DISPLAY_FONT}
            fontWeight={500}
            hold={42}
            theme="dark"
          />
        </TransitionSeries.Sequence>
        <TransitionSeries.Transition
          timing={linearTiming({ durationInFrames: 44 })}
          presentation={focusPull({ blur: 14 })}
        />

        {/* 9. CTA End Card — Introducing (2380f..2692f) */}
        <TransitionSeries.Sequence durationInFrames={312}>
          <Introducing
            eyebrow="Free to download · v1.0.0"
            name="Halcyon Weather"
            logo={<HalcyonMark size={64} color={BRAND.accent} />}
            tagline="github.com/VJ-2303/halcyon-weather"
            accent={BRAND.accent}
            ink={BRAND.ink}
            background={BRAND.bg}
            fontFamily={DISPLAY_FONT}
            theme="dark"
            grain
          />
        </TransitionSeries.Sequence>
      </TransitionSeries>
    </AbsoluteFill>
  );
}
