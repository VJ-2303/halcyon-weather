import { Composition } from "remotion";
import { MyComposition } from "./Composition";
import HalcyonLaunchVideo, {
  meta as halcyonLaunchMeta,
} from "./videos/halcyon-launch";

export const RemotionRoot: React.FC = () => {
  return (
    <>
      <Composition
        id="halcyon-launch"
        component={HalcyonLaunchVideo}
        {...halcyonLaunchMeta}
      />
      <Composition
        id="MyComp"
        component={MyComposition}
        durationInFrames={60}
        fps={30}
        width={1280}
        height={720}
      />
    </>
  );
};
