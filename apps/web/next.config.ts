import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  transpilePackages: ["@cricket-sim/engine"],
  // The corner badge covers the match playback controls; errors still surface.
  devIndicators: false,
};

export default nextConfig;
