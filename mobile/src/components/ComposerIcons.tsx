import React, { useEffect, useState } from "react";
import Svg, { Line, Path, Polygon, Rect } from "react-native-svg";
import {
  EIGNA_MARK_BASE_CROSSINGS,
  EIGNA_MARK_VIEWBOX,
  eignaVoiceWavePaths,
} from "../modelCapabilities";

interface IconProps {
  size?: number;
  color: string;
}

export const PlusIcon: React.FC<IconProps> = ({ size = 20, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Path
      d="M5 12h14M12 5v14"
      stroke={color}
      strokeWidth={1.85}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const MicIcon: React.FC<IconProps> = ({ size = 18, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Path
      d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Path
      d="M19 10v2a7 7 0 0 1-14 0v-2"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Line
      x1="12"
      x2="12"
      y1="19"
      y2="22"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const PaperclipIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Path
      d="m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const ImageIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Rect
      width={18}
      height={18}
      x={3}
      y={3}
      rx={2}
      ry={2}
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Path
      d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const FilmIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Rect
      width={18}
      height={18}
      x={3}
      y={3}
      rx={2}
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Path
      d="M7 3v18M17 3v18M3 12h18"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const PlayIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Polygon
      points="6 3 20 12 6 21 6 3"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const FolderIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Path
      d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const UsersIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Path
      d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Path
      d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Path
      d="M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const BotIcon: React.FC<IconProps> = ({ size = 16, color }) => (
  <Svg width={size} height={size} viewBox="0 0 24 24" fill="none">
    <Rect
      width={16}
      height={12}
      x={4}
      y={8}
      rx={2}
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
    <Path
      d="M12 8V4H8M2 14h2M20 14h2M15 13v2M9 13v2"
      stroke={color}
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </Svg>
);

export const EignaMarkIcon: React.FC<{ height?: number; color: string }> = ({
  height = 17,
  color,
}) => {
  const width = (height * 433.01) / 651.8;
  return (
    <Svg width={width} height={height} viewBox={EIGNA_MARK_VIEWBOX}>
      {EIGNA_MARK_BASE_CROSSINGS.map((d, idx) => (
        <Path key={`eigna-static-${idx}`} d={d} fill={color} />
      ))}
    </Svg>
  );
};

/**
 * Animated 7-crossing Eigna vesica mark for real-time full-duplex voice models.
 * Only ticks while mounted (zero work on non-duplex models).
 */
export const AnimatedEignaVoiceMark: React.FC<{
  height?: number;
  color: string;
  active: boolean;
}> = ({ height = 20, color, active }) => {
  const [frame, setFrame] = useState(0);

  useEffect(() => {
    const stepMs = active ? 90 : 140;
    const timer = setInterval(() => {
      setFrame((prev) => (prev + 1) % 8);
    }, stepMs);
    return () => clearInterval(timer);
  }, [active]);

  const width = (height * 433.01) / 651.8;
  const phase = (2 * Math.PI * frame) / 8;
  const paths = eignaVoiceWavePaths(phase);

  return (
    <Svg width={width} height={height} viewBox={EIGNA_MARK_VIEWBOX}>
      {paths.map((d, idx) => (
        <Path key={`eigna-voice-${idx}`} d={d} fill={color} />
      ))}
    </Svg>
  );
};
